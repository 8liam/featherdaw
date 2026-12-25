//! Request handling for the headless session.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use studio_core::{EditError, EditLabel, PatternId, ProcessorKey, Project};
use studio_plugin::Registry;
use studio_project::midi::{MidiScope, save_midi};
use studio_project::{History, ProjectError, load_project, save_project, user_templates_dir};

use super::audio_edit::edit_audio_file;
use super::config::DEFAULT_RENDER_SAMPLE_RATE;
use super::files::{
    edit_preset, export_package, import_flp, list_templates, save_template, save_user_preset,
    template_project, unpack_package,
};
use super::pitch_edit::PitchJob;
use super::types::{
    AudioEditSpec, BouncePatternSpec, ConsolidateSpec, PitchSpec, Session, SessionCommand,
};
use crate::apply::{Applied, apply, apply_batch};
use crate::catalog::{check_processors, fill_current_points, query_catalog};
use crate::chop::{analyze_audio, plan_audio_to_midi, plan_chop};
use crate::command::Command;
use crate::error::{ControlError, Invalid};
use crate::hints::explain;
use crate::library::{Library, query_library};
use crate::model::TailSpec;
use crate::protocol::RequestPayload;
use crate::protocol::config::PROTOCOL_VERSION;
use crate::query::query;
use crate::render::{
    Bounce, Rendered, plan_consolidation, plan_pattern_bounce, plan_resample, render_consolidation,
    render_stems, render_wav,
};
use crate::view::{Response, SessionStatus};

impl Session {
    /// A session with a new project from the default template.
    pub fn new(registry: Arc<Registry>) -> Self {
        Self {
            project: Project::new_default(),
            path: None,
            history: History::default(),
            dirty: false,
            registry,
            library: None,
            templates_dir: None,
        }
    }

    /// Keeps user templates in `dir` instead of the config directory.
    pub fn with_templates_dir(mut self, dir: PathBuf) -> Self {
        self.templates_dir = Some(dir);
        self
    }

    fn templates_dir(&self) -> Result<PathBuf, ControlError> {
        match &self.templates_dir {
            Some(dir) => Ok(dir.clone()),
            None => Ok(user_templates_dir()?),
        }
    }

    /// Uses `library` instead of scanning the saved folders on first use.
    pub fn with_library(mut self, library: Library) -> Self {
        self.library = Some(library);
        self
    }

    /// The open project.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// File the project was opened from or saved to.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether there are unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Handles one request. Live requests fail with `ControlError::LiveOnly`.
    pub fn handle(&mut self, payload: RequestPayload) -> Result<Response, ControlError> {
        match payload {
            RequestPayload::Hello { protocol_version } => hello(protocol_version),
            RequestPayload::Status => Ok(Response::Status(self.status())),
            RequestPayload::Command(mut command) => {
                fill_current_points(&self.registry, &self.project, &mut command);
                check_processors(&self.registry, &self.project, &command)?;
                let applied = apply(&mut self.project, command)?;
                Ok(self.record(applied))
            }
            RequestPayload::Batch { label, commands } => self.batch(label, commands),
            RequestPayload::Query(read) => query(&self.project, read),
            RequestPayload::Catalog(read) => query_catalog(&self.registry, &self.project, read),
            RequestPayload::Library(read) => {
                let library = self.library()?;
                query_library(&library.config.folders, &library.index, read)
            }
            RequestPayload::Session(command) => self.session(command),
            RequestPayload::Live(_) => Err(ControlError::LiveOnly),
        }
    }

    fn status(&self) -> SessionStatus {
        SessionStatus {
            path: self.path.clone(),
            dirty: self.dirty,
            undo_steps: self.history.undo_len(),
            live: false,
            engine: None,
        }
    }

    fn record(&mut self, applied: Applied) -> Response {
        if let Some(undo) = applied.undo {
            self.history.record(undo.label, undo.inverse);
            self.dirty = true;
        }
        applied.response
    }

    // Processor checks run against the project as it is before the batch, so
    // a batch cannot set a parameter of an effect it adds itself.
    fn batch(
        &mut self,
        label: Option<String>,
        mut commands: Vec<Command>,
    ) -> Result<Response, ControlError> {
        for command in &mut commands {
            fill_current_points(&self.registry, &self.project, command);
            check_processors(&self.registry, &self.project, command)?;
        }
        let applied = apply_batch(&mut self.project, label, commands)?;
        Ok(self.record(applied))
    }

    fn library(&mut self) -> Result<&Library, ControlError> {
        let library = match self.library.take() {
            Some(library) => library,
            None => Library::load()?,
        };
        Ok(self.library.insert(library))
    }

    fn session(&mut self, command: SessionCommand) -> Result<Response, ControlError> {
        match command {
            SessionCommand::Open { .. } | SessionCommand::OpenPackage { .. } if self.dirty => {
                Err(ControlError::Unsaved)
            }
            SessionCommand::New {
                discard_unsaved: false,
                ..
            }
            | SessionCommand::NewFromTemplate {
                discard_unsaved: false,
                ..
            }
            | SessionCommand::ImportFlp {
                discard_unsaved: false,
                ..
            } if self.dirty => Err(ControlError::UnsavedNew),
            SessionCommand::New { name, .. } => {
                self.replace(new_project(name), None);
                Ok(Response::Done)
            }
            SessionCommand::Open { path } => self.open(path),
            SessionCommand::ExportPackage { path } => export_package(&self.project, path),
            SessionCommand::OpenPackage { path, dir } => {
                let project = unpack_package(&path, dir.as_deref())?;
                self.open(project)
            }
            SessionCommand::ImportFlp { path, .. } => {
                let (project, response) = import_flp(&path)?;
                self.replace(project, None);
                Ok(response)
            }
            SessionCommand::NewFromTemplate { template, .. } => {
                let project = template_project(&template, &self.templates_dir()?)?;
                self.replace(project, None);
                Ok(Response::Done)
            }
            SessionCommand::SaveTemplate { name } => {
                save_template(&self.project, &self.templates_dir()?, name)
            }
            SessionCommand::ListTemplates => Ok(list_templates(&self.templates_dir()?)),
            SessionCommand::SavePreset { owner, name, tags } => {
                let key = ProcessorKey::from(owner);
                let config =
                    self.project.processor(key).cloned().ok_or_else(|| {
                        explain(&self.project, EditError::NoProcessor(key).into())
                    })?;
                save_user_preset(config, &name, &tags)
            }
            SessionCommand::EditPreset { preset, change } => edit_preset(&preset, &change),
            SessionCommand::Save { path } => self.save(path),
            SessionCommand::Render(spec) => {
                let settings = spec.settings(DEFAULT_RENDER_SAMPLE_RATE)?;
                let report = render_wav(&self.project, Arc::clone(&self.registry), &settings)?;
                Ok(Response::Rendered(report))
            }
            SessionCommand::ExportMidi { path, pattern } => {
                export_midi(&self.project, path, pattern)
            }
            SessionCommand::RenderStems(spec) => {
                let settings = spec.settings(&self.project.meta.name, DEFAULT_RENDER_SAMPLE_RATE);
                let report = render_stems(&self.project, Arc::clone(&self.registry), &settings)?;
                Ok(Response::StemsRendered(report))
            }
            SessionCommand::Consolidate(spec) => self.consolidate(&spec),
            SessionCommand::BouncePattern(spec) => self.bounce_pattern(&spec),
            SessionCommand::Resample(spec) => {
                let dir = spec.dir(self.path.as_deref())?;
                let plan = plan_resample(&self.project, &spec, &dir)
                    .map_err(|error| explain(&self.project, error))?;
                self.render_and_place(&plan, &dir, spec.sample_rate, spec.tail())
            }
            SessionCommand::AnalyzeAudio(spec) => analyze_audio(&self.project, &spec)
                .map(Response::AudioAnalyzed)
                .map_err(|error| explain(&self.project, error)),
            SessionCommand::ChopAudio(spec) => {
                let applied = plan_chop(&self.project, &spec)
                    .and_then(|plan| plan.apply(&mut self.project))
                    .map_err(|error| explain(&self.project, error))?;
                Ok(self.record(applied))
            }
            SessionCommand::AudioToMidi(spec) => {
                let applied = plan_audio_to_midi(&self.project, &spec)
                    .and_then(|plan| plan.apply(&mut self.project))
                    .map_err(|error| explain(&self.project, error))?;
                Ok(self.record(applied))
            }
            SessionCommand::EditAudioFile(spec) => self.edit_audio_file(spec),
            SessionCommand::EditPitch { spec } => self.edit_pitch(spec),
            SessionCommand::Undo => self.step(History::undo),
            SessionCommand::Redo => self.step(History::redo),
        }
    }

    /// Renders the clips, then swaps them for the audio as one undo step.
    /// The file is removed again if the swap fails.
    fn consolidate(&mut self, spec: &ConsolidateSpec) -> Result<Response, ControlError> {
        let dir = spec.dir(self.path.as_deref())?;
        let plan = plan_consolidation(&self.project, &spec.clips, &dir)?;
        self.render_and_place(&plan, &dir, spec.sample_rate, spec.tail.unwrap_or_default())
    }

    /// Renders the pattern, then places the audio as one undo step.
    fn bounce_pattern(&mut self, spec: &BouncePatternSpec) -> Result<Response, ControlError> {
        let dir = spec.dir(self.path.as_deref())?;
        let plan = plan_pattern_bounce(&self.project, spec.pattern, spec.track, spec.start, &dir)?;
        self.render_and_place(&plan, &dir, spec.sample_rate, spec.tail.unwrap_or_default())
    }

    /// Renders `plan`, then applies it as one undo step. The file is removed
    /// again if that fails.
    fn render_and_place(
        &mut self,
        plan: &impl Bounce,
        dir: &Path,
        sample_rate: Option<u32>,
        tail: TailSpec,
    ) -> Result<Response, ControlError> {
        let report = render_consolidation(
            plan.song(),
            Arc::clone(&self.registry),
            dir,
            sample_rate.unwrap_or(DEFAULT_RENDER_SAMPLE_RATE),
            tail,
        )?;
        let rendered = Rendered {
            frames: report.frames,
            peak: report.peak,
            sample_rate: report.sample_rate,
        };
        match plan.apply(&mut self.project, rendered) {
            Ok(applied) => Ok(self.record(applied)),
            Err(error) => {
                let _ = std::fs::remove_file(&plan.song().path);
                Err(error)
            }
        }
    }

    /// Writes the edited file, then places it or points a clip or channel at
    /// it as one undo step when asked. A new file is removed again if that
    /// fails.
    fn edit_audio_file(&mut self, spec: AudioEditSpec) -> Result<Response, ControlError> {
        let edit = spec
            .resolve(&self.project, self.path.as_deref())
            .and_then(|job| edit_audio_file(&job))
            .map_err(|error| explain(&self.project, error))?;
        let Some(follow_up) = edit.follow_up.clone() else {
            return Ok(edit.response(None));
        };
        match apply(&mut self.project, follow_up) {
            Ok(applied) => {
                let placed = self.record(applied);
                Ok(edit.response(Some(&placed)))
            }
            Err(error) => {
                edit.discard();
                Err(explain(&self.project, error))
            }
        }
    }

    /// Runs a pitch request, then applies it as one undo step. The render is
    /// removed again if that fails.
    fn edit_pitch(&mut self, spec: PitchSpec) -> Result<Response, ControlError> {
        let result = PitchJob::plan(&self.project, self.path.as_deref(), spec)?.run()?;
        match result.finish(&mut self.project) {
            Ok(applied) => Ok(self.record(applied)),
            Err(error) => {
                result.discard();
                Err(error)
            }
        }
    }

    fn open(&mut self, path: PathBuf) -> Result<Response, ControlError> {
        let loaded = load_project(&path)?;
        self.replace(loaded.project, Some(path.clone()));
        Ok(Response::Opened {
            path,
            missing_samples: loaded.missing_samples,
        })
    }

    fn save(&mut self, path: Option<PathBuf>) -> Result<Response, ControlError> {
        let path = path
            .or_else(|| self.path.clone())
            .ok_or(ControlError::NoPath)?;
        save_project(&self.project, &path)?;
        self.path = Some(path.clone());
        self.dirty = false;
        self.history.mark_clean();
        Ok(Response::Saved { path })
    }

    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.project = project;
        self.path = path;
        self.history = History::default();
        self.dirty = false;
    }

    fn step(
        &mut self,
        step: fn(&mut History, &mut Project) -> Result<Option<EditLabel>, ProjectError>,
    ) -> Result<Response, ControlError> {
        let label = step(&mut self.history, &mut self.project)?;
        if label.is_some() {
            self.dirty = !self.history.is_clean();
        }
        Ok(Response::History {
            label: label.map(|label| label.0.into_owned()),
        })
    }
}

/// A new project from the default template, created now. Shared by the
/// headless session and the app.
pub fn new_project(name: Option<String>) -> Project {
    let mut project = Project::new_default();
    if let Some(name) = name {
        project.meta.name = name;
    }
    project.meta.created_unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    project
}

/// Writes a pattern, or the arrangement when `pattern` is `None`, to a
/// `.mid` file. Shared by the headless session and the app.
pub fn export_midi(
    project: &Project,
    path: PathBuf,
    pattern: Option<PatternId>,
) -> Result<Response, ControlError> {
    if !path.is_absolute() {
        return Err(Invalid::MidiPath(path).into());
    }
    let scope = pattern.map_or(MidiScope::Song, MidiScope::Pattern);
    let song = save_midi(project, scope, &path)?;
    match (song, pattern) {
        (Some(song), _) => Ok(Response::MidiExported {
            path,
            tracks: song.parts.len(),
            notes: song.note_count(),
        }),
        (None, Some(id)) => Err(explain(project, EditError::PatternNotFound(id).into())),
        (None, None) => Err(ControlError::Invalid(Invalid::MidiPath(path))),
    }
}

fn hello(protocol_version: u32) -> Result<Response, ControlError> {
    if protocol_version != PROTOCOL_VERSION {
        return Err(ControlError::ProtocolVersion {
            client: protocol_version,
            server: PROTOCOL_VERSION,
        });
    }
    Ok(Response::Hello {
        protocol_version: PROTOCOL_VERSION,
        live: false,
    })
}
