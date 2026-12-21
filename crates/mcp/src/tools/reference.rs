//! Reference song tools, adapted from `studio-reference`.
//!
//! The reference may be any absolute path to an existing audio file, as
//! MIDI import allows: it is only read, never placed on the playlist. Plans
//! are made on a copy of the project ([`Studio::project_copy`]) and applied
//! stage by stage through the mix assistant's `run_plan`, so path rules,
//! undo and both modes work as for `mix_apply_suggestions`. Comparisons
//! render through the session (or the app in live mode) with
//! `SessionCommand::Render`.

use std::path::Path;
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use studio_control::{BitDepthSpec, RenderSpec, RequestPayload, Response, SessionCommand};
use studio_mixassist::MixAnalyzeRequest;
use studio_plugin::Registry;
use studio_reference::config::compare::{RENDER_FILE, RENDER_SAMPLE_RATE};
use studio_reference::config::tools::{ANALYZE, BUILD, COMPARE, MODE_NOTE, PLAN, PROVIDER};
use studio_reference::{
    AnalyzeRequest, BuildRequest, BuildResponse, CompareRequest, PlanRequest, ReferenceError,
    tool_specs,
};

use super::mixassist::run_plan;
use super::registry::{Effect, ToolRegistry, ToolResult, object_schema, parse};
use crate::backend::Studio;
use crate::error::ToolError;
use crate::extension::ToolProvider;

/// The reference song tools.
pub struct ReferenceTools;

type Handler = Box<dyn Fn(&mut Studio, Value) -> ToolResult + Send + Sync>;

impl ToolProvider for ReferenceTools {
    fn name(&self) -> &'static str {
        PROVIDER
    }

    fn register(&self, registry: &mut ToolRegistry) {
        // Plans and measurements use built-in processors only.
        let processors = Arc::new(Registry::with_builtins());
        for spec in tool_specs() {
            let Some((effect, handler)) = handler(spec.name, &processors) else {
                tracing::warn!(tool = spec.name, "no adapter for reference tool");
                continue;
            };
            registry.add_raw(
                spec.name,
                format!("{}{MODE_NOTE}", spec.description),
                object_schema(spec.input_schema),
                effect,
                handler,
            );
        }
    }
}

fn typed<A, F>(processors: &Arc<Registry>, run: F) -> Handler
where
    A: DeserializeOwned,
    F: Fn(&mut Studio, &Arc<Registry>, A) -> ToolResult + Send + Sync + 'static,
{
    let processors = Arc::clone(processors);
    Box::new(move |studio, args| run(studio, &processors, parse(args)?))
}

fn handler(name: &str, processors: &Arc<Registry>) -> Option<(Effect, Handler)> {
    Some(match name {
        ANALYZE => (Effect::Read, typed(processors, analyze)),
        PLAN => (Effect::Read, typed(processors, plan)),
        BUILD => (Effect::Edit, typed(processors, build)),
        COMPARE => (Effect::Read, typed(processors, compare)),
        _ => return None,
    })
}

fn json(value: &impl Serialize) -> ToolResult {
    Ok(serde_json::to_value(value)?)
}

/// Maps a reference error onto the server's error kinds.
fn tool_error(error: ReferenceError) -> ToolError {
    match error {
        ReferenceError::Control(control) => control.into(),
        ReferenceError::Mix(mix) => mix.into(),
        ReferenceError::Compose(compose) => ToolError::Compose(compose),
        ReferenceError::Analysis { source, .. } => ToolError::Analysis(source),
        ReferenceError::Io(io) => ToolError::Io(io),
        ReferenceError::Wav(wav) => ToolError::Io(std::io::Error::other(wav.to_string())),
        ReferenceError::Invalid(_) | ReferenceError::NoPreset(_) => {
            ToolError::Arguments(error.to_string())
        }
        ReferenceError::UnexpectedResponse(_) => ToolError::Unexpected(error.to_string()),
    }
}

fn path_error(path: &Path, reason: &'static str) -> ToolError {
    ToolError::Path {
        path: path.to_path_buf(),
        reason,
    }
}

/// A reference or render to read: absolute, an audio extension, existing.
/// It may be outside the library folders, since it is only analyzed.
fn check_audio_file(path: &Path) -> Result<(), ToolError> {
    if !path.is_absolute() {
        return Err(path_error(path, "must be an absolute path"));
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let known = extension.is_some_and(|extension| {
        studio_library::config::AUDIO_EXTENSIONS
            .iter()
            .any(|(names, _)| names.contains(&extension.as_str()))
    });
    if !known {
        return Err(path_error(
            path,
            "must be an audio file (wav, flac, mp3, ogg, aiff)",
        ));
    }
    if !path.is_file() {
        return Err(path_error(path, "file does not exist"));
    }
    Ok(())
}

fn analyze(_: &mut Studio, _: &Arc<Registry>, request: AnalyzeRequest) -> ToolResult {
    check_audio_file(&request.path)?;
    json(&studio_reference::analyze(&request).map_err(tool_error)?)
}

fn plan(studio: &mut Studio, processors: &Arc<Registry>, request: PlanRequest) -> ToolResult {
    check_audio_file(&request.path)?;
    let project = studio.project_copy()?;
    let (response, _) =
        studio_reference::plan(&project, Arc::clone(processors), &request).map_err(tool_error)?;
    json(&response)
}

fn build(studio: &mut Studio, processors: &Arc<Registry>, request: BuildRequest) -> ToolResult {
    check_audio_file(&request.path)?;
    let project = studio.project_copy()?;
    let planning = PlanRequest {
        path: request.path.clone(),
        overrides: request.overrides.clone(),
        options: request.options.clone(),
    };
    let (mut planned, built) =
        studio_reference::plan(&project, Arc::clone(processors), &planning).map_err(tool_error)?;
    if request.mix.unwrap_or(false) {
        let mix = MixAnalyzeRequest {
            target_lufs: planned.profile.mix.value.integrated_lufs,
            ..MixAnalyzeRequest::default()
        };
        let suggested = studio_mixassist::mix_analyze(&built, Arc::clone(processors), &mix)?;
        planned.plan.stages.extend(suggested.plan.stages);
        planned.summary.push_str("\nMix assistant: ");
        planned.summary.push_str(&suggested.summary);
    }
    let applied = run_plan(studio, project, &planned.plan)?;
    json(&BuildResponse { planned, applied })
}

fn compare(studio: &mut Studio, processors: &Arc<Registry>, request: CompareRequest) -> ToolResult {
    check_audio_file(&request.path)?;
    let dir = tempfile::tempdir()?;
    let rendered = match &request.rendered_path {
        Some(path) => {
            check_audio_file(path)?;
            path.clone()
        }
        None => {
            let path = dir.path().join(RENDER_FILE);
            let spec = RenderSpec {
                path: path.clone(),
                sample_rate: Some(RENDER_SAMPLE_RATE),
                format: None,
                bit_depth: Some(BitDepthSpec::Pcm24),
                tail: None,
                range: None,
                mp3_kbps: None,
                ogg_quality: None,
                dither: None,
                level: None,
                pattern: None,
            };
            match studio.request(RequestPayload::Session(SessionCommand::Render(spec)))? {
                Response::Rendered(_) => path,
                other => return Err(ToolError::Unexpected(format!("{other:?}"))),
            }
        }
    };
    // Suggestions name the master EQ and limiter when the project can be
    // read (in live mode only when it is saved); otherwise they say what to add.
    let targets = studio
        .project_copy()
        .ok()
        .and_then(|project| studio_reference::targets(&project, processors).ok())
        .unwrap_or_default();
    let response = studio_reference::compare_to_reference(
        &request.path,
        &request.overrides,
        &rendered,
        &targets,
    )
    .map_err(tool_error)?;
    json(&response)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]

    use super::check_audio_file;

    #[test]
    fn reference_paths_must_be_absolute_existing_audio() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("song.wav");
        std::fs::write(&wav, b"").unwrap();
        assert!(check_audio_file(&wav).is_ok());
        assert!(check_audio_file(std::path::Path::new("song.wav")).is_err());
        assert!(check_audio_file(&dir.path().join("missing.wav")).is_err());
        let text = dir.path().join("notes.txt");
        std::fs::write(&text, b"").unwrap();
        assert!(check_audio_file(&text).is_err());
    }
}
