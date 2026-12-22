//! Requests applied on the main thread through the app's stores.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gpui::App;
use studio_control::{
    Applied, AudioEditSpec, AudioProbes, AudioToMidiSpec, BouncePatternSpec, ChopAudioSpec,
    ConsolidateSpec, ControlError, CrashedPluginView, EngineHealth, GhostNotesView, Invalid,
    LaunchAction, LaunchedTrackView, LaunchesView, Library, LiveCommand, PanelSpec,
    PatternEditorSpec, PitchJob, PitchSpec, PlayModeSpec, PluginsView, ProcessorOwner,
    PunchModeSpec, PunchSpec, QueuedLaunchView, RecordFilterView, RenderSettings, RequestPayload,
    ResampleSpec, Response, SessionCommand, SessionStatus, StemSettings, ThemeSpec, ThemeView,
    UiView, WireError, amplitude_db, analyze_audio, apply_batch_probed, apply_probed,
    check_processors, check_sample_path, edit_audio_file, edit_preset, effect_meters_readout,
    explain, export_midi, export_package, fill_current_points, hosted_plugin, import_flp,
    list_templates, new_project, pending_resynthesis, plan_chop, query, query_catalog,
    query_library, render_wav, save_template, save_user_preset, template_project, unpack_package,
    visualizer_readout,
};
use studio_core::audio::LaunchTarget;
use studio_core::{
    EditError, EngineCommand, LaunchQuantize, MAX_LAUNCH_SCENES, PanelKind, PlayMode,
    PlaylistTrackId, ProcessorKey, Project, ThemeChoice, Tick,
};
use studio_library::LibraryConfig;
use studio_media::pitch::clip_voice;
use studio_plugin::Registry;
use studio_project::{ProcessorHost, user_templates_dir};
use studio_state::steps::PatternEditTarget;
use studio_state::{
    AppState, COUNT_IN_BARS_RANGE, EngineBridge, PitchSource, Punch, RecordFilter, ScoreDumpError,
};

use super::config::{
    COUNT_IN_OUT_OF_RANGE, EMPTY_PUNCH, ENGINE_RUNNING_WITHIN, HINT_PREFIX, KEY_OUT_OF_RANGE,
    MAX_MIDI_KEY, NO_EDITOR, NO_SCORE_CHANNEL, NOT_LAUNCHED, NOTHING_RECORDED, OFFSET_OUT_OF_RANGE,
    PANEL_ORDER, PERFORMANCE_OFF, REDO_HINT_PREFIX, TASK_DROPPED, UNDO_HINT_PREFIX, UNSAVED,
};
use super::server::wire;
use super::types::{Change, Handled, Reply};
use crate::project_files::{open_untitled, synced_project};
use crate::utils::{save_record_offset, save_theme};

/// Handles one request. Hello is answered by the connection thread.
/// `probes` holds the audio files the payload places, read ahead.
pub(crate) fn handle(payload: RequestPayload, probes: &AudioProbes, cx: &mut App) -> Handled {
    match payload {
        // The connection thread answers hello itself; status is the closest reply.
        RequestPayload::Hello { .. } | RequestPayload::Status => Handled::Ready(Ok(status(cx))),
        RequestPayload::Command(command) => change(Change::One(command), probes, cx),
        RequestPayload::Batch { label, commands } => {
            change(Change::Batch { label, commands }, probes, cx)
        }
        RequestPayload::Query(read) => {
            let project = AppState::global(cx).project.read(cx).project();
            Handled::Ready(query(project, read).map_err(wire))
        }
        RequestPayload::Catalog(read) => {
            let app = AppState::global(cx);
            let project = app.project.read(cx).project();
            let registry = app.engine.read(cx).processors().registry();
            Handled::Ready(query_catalog(registry, project, read).map_err(wire))
        }
        RequestPayload::Library(read) => {
            let store = AppState::global(cx).library.read(cx);
            let library = Library {
                config: LibraryConfig {
                    folders: store.folders().to_vec(),
                },
                index: store.index().clone(),
            };
            Handled::Ready(query_library(&library, read).map_err(wire))
        }
        RequestPayload::Session(command) => session(command, cx),
        RequestPayload::Live(command) => Handled::Ready(live(command, cx)),
    }
}

fn status(cx: &mut App) -> Response {
    let engine = engine_health(cx);
    let store = AppState::global(cx).project.read(cx);
    Response::Status(SessionStatus {
        path: store.path().map(PathBuf::from),
        dirty: store.is_dirty(),
        undo_steps: store.history_len(),
        live: true,
        engine: Some(engine),
    })
}

/// Polls the engine, then reports whether it runs and the master level.
pub(super) fn engine_health(cx: &mut App) -> EngineHealth {
    let bridge = AppState::global(cx).engine.clone();
    bridge.update(cx, |bridge, cx| bridge.tick(cx));
    let health = bridge.read(cx).health();
    let peak = health.master_peak;
    EngineHealth {
        device: health.device,
        running: health.attached
            && health
                .since_callback
                .is_some_and(|since| since <= ENGINE_RUNNING_WITHIN),
        sample_rate: health.sample_rate,
        last_callback_ms: health
            .since_callback
            .map(|since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX)),
        master_peak_db: amplitude_db(peak),
        xruns: health.xruns,
        missing_device: health.missing_device,
    }
}

fn registry(cx: &App) -> Arc<Registry> {
    Arc::clone(AppState::global(cx).engine.read(cx).processors().registry())
}

fn show_hint(text: String, cx: &mut App) {
    AppState::global(cx)
        .workspace
        .clone()
        .update(cx, |workspace, cx| workspace.set_hint(text, cx));
}

/// Applies a command or batch, once the files it gives to a Filament have
/// been analyzed on a background thread. A file that fails is left for
/// `edit` to report.
fn change(change: Change, probes: &AudioProbes, cx: &mut App) -> Handled {
    let app = AppState::global(cx);
    let files = pending_resynthesis(app.project.read(cx).project(), change.commands());
    if files.is_empty() {
        return Handled::Ready(edit(change, probes, cx));
    }
    let engine = app.engine.clone();
    let probes = probes.clone();
    let (done, analyzed) = async_channel::bounded(files.len());
    let count = files.len();
    engine.update(cx, |bridge, cx| {
        for file in files {
            let done = done.clone();
            bridge.analyze(
                file,
                move |_, _| {
                    let _ = done.try_send(());
                },
                cx,
            );
        }
    });
    Handled::Later(cx.spawn(async move |cx| {
        for _ in 0..count {
            analyzed.recv().await.map_err(|_| TASK_DROPPED)?;
        }
        cx.update(|cx| edit(change, &probes, cx))
    }))
}

/// Applies a command or batch as one undo step through the project store,
/// so history, the dirty flag, the engine and the UI all follow.
fn edit(mut change: Change, probes: &AudioProbes, cx: &mut App) -> Reply {
    let registry = registry(cx);
    let store = AppState::global(cx).project.clone();
    for command in change.commands_mut() {
        fill_current_points(&registry, store.read(cx).project(), command);
    }
    // Processor checks run against the project before the batch, as in the
    // headless session.
    for command in change.commands() {
        check_processors(&registry, store.read(cx).project(), command).map_err(wire)?;
    }
    commit(
        |project| match change {
            Change::One(command) => apply_probed(project, command, probes),
            Change::Batch { label, commands } => {
                apply_batch_probed(project, label, commands, probes)
            }
        },
        cx,
    )
}

/// Runs `change` through the project store as one undo step and names it in
/// the hint bar.
fn commit(
    change: impl FnOnce(&mut Project) -> Result<Applied, ControlError>,
    cx: &mut App,
) -> Reply {
    let store = AppState::global(cx).project.clone();
    let (response, label) = store
        .update(cx, |store, cx| {
            store.apply_with(
                |project| {
                    let Applied { response, undo } = change(project)?;
                    let label = undo.as_ref().map(|undo| undo.label.0.to_string());
                    let undo = undo.map(|undo| (undo.label, undo.inverse));
                    Ok::<_, ControlError>(((response, label), undo))
                },
                cx,
            )
        })
        .map_err(wire)?;
    if let Some(label) = label {
        show_hint(format!("{HINT_PREFIX} {label}"), cx);
    }
    Ok(response)
}

fn session(command: SessionCommand, cx: &mut App) -> Handled {
    match command {
        SessionCommand::Undo => Handled::Ready(Ok(history(false, cx))),
        SessionCommand::Redo => Handled::Ready(Ok(history(true, cx))),
        SessionCommand::Save { path } => save(path, cx),
        SessionCommand::Open { path } => open(path, cx),
        SessionCommand::New {
            name,
            discard_unsaved,
        } => Handled::Ready(replace_untitled(discard_unsaved, cx, || {
            Ok(new_project(name))
        })),
        SessionCommand::ExportMidi { path, pattern } => {
            let project = AppState::global(cx).project.read(cx).project().clone();
            let task = cx
                .background_executor()
                .spawn(async move { export_midi(&project, path, pattern) });
            Handled::Later(cx.spawn(async move |_| task.await.map_err(wire)))
        }
        SessionCommand::Render(spec) => match spec.settings(studio_core::DEFAULT_SAMPLE_RATE) {
            Ok(settings) => render(settings, cx),
            Err(error) => Handled::Ready(Err(wire(error.into()))),
        },
        SessionCommand::RenderStems(spec) => {
            let name = AppState::global(cx)
                .project
                .read(cx)
                .project()
                .meta
                .name
                .clone();
            render_stems(spec.settings(&name, studio_core::DEFAULT_SAMPLE_RATE), cx)
        }
        SessionCommand::Consolidate(spec) => consolidate(spec, cx),
        SessionCommand::BouncePattern(spec) => bounce_pattern(spec, cx),
        SessionCommand::Resample(spec) => resample(spec, cx),
        SessionCommand::AnalyzeAudio(spec) => {
            let project = AppState::global(cx).project.read(cx).project().clone();
            let task = cx.background_executor().spawn(async move {
                analyze_audio(&project, &spec).map_err(|error| explain(&project, error))
            });
            Handled::Later(
                cx.spawn(async move |_| task.await.map(Response::AudioAnalyzed).map_err(wire)),
            )
        }
        SessionCommand::AudioToMidi(spec) => audio_to_midi(spec, cx),
        SessionCommand::ChopAudio(spec) => chop_audio(spec, cx),
        SessionCommand::EditAudioFile(spec) => edit_audio(spec, cx),
        SessionCommand::EditPitch { spec } => edit_pitch(spec, cx),
        SessionCommand::ExportPackage { path } => {
            let project = synced_project(cx);
            let task = cx
                .background_executor()
                .spawn(async move { export_package(&project, path) });
            Handled::Later(cx.spawn(async move |_| task.await.map_err(wire)))
        }
        SessionCommand::OpenPackage { path, dir } => open_package(path, dir, cx),
        SessionCommand::ImportFlp {
            path,
            discard_unsaved,
        } => import_flp_file(path, discard_unsaved, cx),
        SessionCommand::NewFromTemplate {
            template,
            discard_unsaved,
        } => Handled::Ready(replace_untitled(discard_unsaved, cx, || {
            let dir = user_templates_dir().map_err(|error| wire(error.into()))?;
            template_project(&template, &dir).map_err(wire)
        })),
        SessionCommand::SaveTemplate { name } => {
            let dir = match user_templates_dir() {
                Ok(dir) => dir,
                Err(error) => return Handled::Ready(Err(wire(error.into()))),
            };
            let project = synced_project(cx);
            let task = cx
                .background_executor()
                .spawn(async move { save_template(&project, &dir, name) });
            Handled::Later(cx.spawn(async move |_| task.await.map_err(wire)))
        }
        SessionCommand::ListTemplates => Handled::Ready(
            user_templates_dir()
                .map(|dir| list_templates(&dir))
                .map_err(|error| wire(error.into())),
        ),
        SessionCommand::SavePreset { owner, name, tags } => {
            Handled::Ready(save_preset(owner.into(), &name, &tags, cx))
        }
        SessionCommand::EditPreset { preset, change } => {
            Handled::Ready(edit_preset(&preset, &change).map_err(wire))
        }
    }
}

/// Saves the live state of a channel's or slot's processor as a user
/// preset. A hosted plugin is asked for its state first, as the editor's
/// save does, since the project's copy can lag behind.
fn save_preset(key: ProcessorKey, name: &str, tags: &[String], cx: &mut App) -> Reply {
    let app = AppState::global(cx);
    let (project, engine) = (app.project.clone(), app.engine.clone());
    let config = engine.update(cx, |engine, cx| {
        let project = project.read(cx).project();
        engine.processors_mut().live_config(project, key)
    });
    let config = config.ok_or_else(|| {
        let project = project.read(cx).project();
        wire(explain(project, EditError::NoProcessor(key).into()))
    })?;
    save_user_preset(config, name, tags).map_err(wire)
}

/// Replaces the project with a new, untitled one only when nothing unsaved
/// would be lost or `discard` allows it; never asks.
fn replace_untitled(
    discard: bool,
    cx: &mut App,
    build: impl FnOnce() -> Result<Project, WireError>,
) -> Reply {
    if !discard && AppState::global(cx).project.read(cx).is_dirty() {
        return Err(wire(ControlError::UnsavedNew));
    }
    let project = build()?;
    open_untitled(project, cx);
    Ok(Response::Done)
}

/// Reads an FL Studio project on a background thread, then opens it as a
/// new, untitled project, like `replace_untitled`.
fn import_flp_file(path: PathBuf, discard: bool, cx: &mut App) -> Handled {
    if !discard && AppState::global(cx).project.read(cx).is_dirty() {
        return Handled::Ready(Err(wire(ControlError::UnsavedNew)));
    }
    let task = cx
        .background_executor()
        .spawn(async move { import_flp(&path) });
    Handled::Later(cx.spawn(async move |cx| {
        let (project, response) = task.await.map_err(wire)?;
        cx.update(|cx| open_untitled(project, cx));
        Ok(response)
    }))
}

/// Unpacks on a background thread, then opens the project like `open`.
fn open_package(path: PathBuf, dir: Option<PathBuf>, cx: &mut App) -> Handled {
    let store = AppState::global(cx).project.clone();
    if store.read(cx).is_dirty() {
        return Handled::Ready(Err(UNSAVED.into()));
    }
    let unpack = cx
        .background_executor()
        .spawn(async move { unpack_package(&path, dir.as_deref()) });
    Handled::Later(cx.spawn(async move |cx| {
        let project = unpack.await.map_err(wire)?;
        let task = cx.update(|cx| store.update(cx, |store, cx| store.open(project, cx)));
        task.await.map_err(state_error)?;
        cx.update(|cx| opened(&store, cx))
    }))
}

/// The reply to a finished open: the file and the samples not found.
fn opened(store: &gpui::Entity<studio_state::ProjectStore>, cx: &App) -> Reply {
    let store = store.read(cx);
    let missing_samples = store
        .project()
        .samples
        .iter()
        .filter(|sample| !sample.path.is_file())
        .map(|sample| sample.id)
        .collect();
    store
        .path()
        .map(|path| Response::Opened {
            path: PathBuf::from(path),
            missing_samples,
        })
        .ok_or_else(|| TASK_DROPPED.into())
}

fn history(redo: bool, cx: &mut App) -> Response {
    let store = AppState::global(cx).project.clone();
    let label = store.update(cx, |store, cx| {
        if redo {
            store.redo_labelled(cx)
        } else {
            store.undo_labelled(cx)
        }
    });
    if let Some(label) = &label {
        let prefix = if redo {
            REDO_HINT_PREFIX
        } else {
            UNDO_HINT_PREFIX
        };
        show_hint(format!("{prefix} {label}"), cx);
    }
    Response::History { label }
}

/// Saves like the File menu: panel layout and plugin state first, no dialog.
fn save(path: Option<PathBuf>, cx: &mut App) -> Handled {
    let app = AppState::global(cx);
    let store = app.project.clone();
    let engine = app.engine.clone();
    let panels = app.workspace.read(cx).panels;
    if path.is_none() && store.read(cx).path().is_none() {
        return Handled::Ready(Err(wire(ControlError::NoPath)));
    }
    let task = store.update(cx, |store, cx| {
        store.sync_panel_visibility(|kind| panels.is_visible(kind));
        engine.update(cx, |bridge, _| {
            store.sync_processor_blobs(bridge.processors_mut());
        });
        store.save(path, cx)
    });
    Handled::Later(cx.spawn(async move |cx| {
        task.await.map_err(state_error)?;
        let path = cx.update(|cx| store.read(cx).path().map(PathBuf::from));
        path.map(|path| Response::Saved { path })
            .ok_or_else(|| TASK_DROPPED.into())
    }))
}

/// Opens a file only when nothing unsaved would be lost; never asks.
fn open(path: PathBuf, cx: &mut App) -> Handled {
    let store = AppState::global(cx).project.clone();
    if store.read(cx).is_dirty() {
        return Handled::Ready(Err(UNSAVED.into()));
    }
    let task = store.update(cx, |store, cx| store.open(path, cx));
    Handled::Later(cx.spawn(async move |cx| {
        task.await.map_err(state_error)?;
        cx.update(|cx| opened(&store, cx))
    }))
}

/// Renders the song as it is now on a background thread, with the built-in
/// processors only, like a headless render.
fn render(settings: RenderSettings, cx: &mut App) -> Handled {
    let project = AppState::global(cx).project.read(cx).project().clone();
    let registry = Arc::new(Registry::with_builtins());
    let task = cx
        .background_executor()
        .spawn(async move { render_wav(&project, registry, &settings) });
    Handled::Later(cx.spawn(async move |_| task.await.map(Response::Rendered).map_err(wire)))
}

/// Renders the stems as the song is now on a background thread, with the
/// built-in processors only, like a headless render.
fn render_stems(settings: StemSettings, cx: &mut App) -> Handled {
    let project = AppState::global(cx).project.read(cx).project().clone();
    let registry = Arc::new(Registry::with_builtins());
    let task = cx
        .background_executor()
        .spawn(async move { studio_control::render_stems(&project, registry, &settings) });
    Handled::Later(cx.spawn(async move |_| task.await.map(Response::StemsRendered).map_err(wire)))
}

/// Consolidates through the app's own processors and samples, as the
/// playlist menu does.
fn consolidate(spec: ConsolidateSpec, cx: &mut App) -> Handled {
    let path = AppState::global(cx)
        .project
        .read(cx)
        .path()
        .map(PathBuf::from);
    let dir = match spec.dir(path.as_deref()) {
        Ok(dir) => dir,
        Err(error) => return Handled::Ready(Err(wire(error))),
    };
    let task = crate::bounce::consolidate(spec.clips, dir, spec.tail.unwrap_or_default(), cx);
    Handled::Later(cx.spawn(async move |_| task.await.map_err(wire)))
}

/// Bounces a pattern through the app's own processors and samples, as
/// consolidate does.
fn bounce_pattern(spec: BouncePatternSpec, cx: &mut App) -> Handled {
    let path = AppState::global(cx)
        .project
        .read(cx)
        .path()
        .map(PathBuf::from);
    let dir = match spec.dir(path.as_deref()) {
        Ok(dir) => dir,
        Err(error) => return Handled::Ready(Err(wire(error))),
    };
    let task = crate::bounce::bounce_pattern(spec, dir, cx);
    Handled::Later(cx.spawn(async move |_| task.await.map_err(wire)))
}

/// Resamples through the app's own processors and samples, as the channel
/// and mixer menus do.
fn resample(spec: ResampleSpec, cx: &mut App) -> Handled {
    let store = AppState::global(cx).project.clone();
    let path = store.read(cx).path().map(PathBuf::from);
    let dir = match spec.dir(path.as_deref()) {
        Ok(dir) => dir,
        Err(error) => return Handled::Ready(Err(wire(error))),
    };
    let task = crate::bounce::resample(spec, dir, cx);
    Handled::Later(cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| result.map_err(|error| wire(explain(store.read(cx).project(), error))))
    }))
}

/// Decodes and cuts the audio on a background thread, then loads the slices
/// through the project store as one undo step.
fn chop_audio(spec: ChopAudioSpec, cx: &mut App) -> Handled {
    let project = AppState::global(cx).project.read(cx).project().clone();
    let task = cx
        .background_executor()
        .spawn(async move { plan_chop(&project, &spec).map_err(|error| explain(&project, error)) });
    Handled::Later(cx.spawn(async move |cx| {
        let plan = task.await.map_err(wire)?;
        cx.update(|cx| commit(|project| plan.apply(project), cx))
    }))
}

/// Finds the notes on a background thread, then writes them as one undo step.
fn audio_to_midi(spec: AudioToMidiSpec, cx: &mut App) -> Handled {
    let task = crate::audio_to_midi::plan(spec, cx);
    Handled::Later(cx.spawn(async move |cx| {
        let plan = task.await.map_err(wire)?;
        cx.update(|cx| commit(|project| plan.apply(project), cx))
    }))
}

/// Writes the edited file on a background thread, then places it or points a
/// clip or channel at it through the project store as one undo step when
/// asked. A new file is removed again if that fails.
fn edit_audio(spec: AudioEditSpec, cx: &mut App) -> Handled {
    let store = AppState::global(cx).project.read(cx);
    let job = match spec.resolve(store.project(), store.path()) {
        Ok(job) => job,
        Err(error) => return Handled::Ready(Err(wire(explain(store.project(), error)))),
    };
    let task = cx
        .background_executor()
        .spawn(async move { edit_audio_file(&job) });
    Handled::Later(cx.spawn(async move |cx| {
        let edit = task.await.map_err(wire)?;
        let Some(follow_up) = edit.follow_up.clone() else {
            return Ok(edit.response(None));
        };
        let placed = cx.update(|cx| edit_one(follow_up, cx));
        match placed {
            Ok(response) => Ok(edit.response(Some(&response))),
            Err(error) => {
                edit.discard();
                Err(error)
            }
        }
    }))
}

/// Detects, edits and renders on a background thread, then swaps the clip
/// or adds the pattern through the project store as one undo step. The
/// render is removed again if that fails.
fn edit_pitch(spec: PitchSpec, cx: &mut App) -> Handled {
    let store = AppState::global(cx).project.clone();
    let planned = {
        let store = store.read(cx);
        PitchJob::plan(store.project(), store.path(), spec)
    };
    let job = match planned {
        Ok(job) => job,
        Err(error) => return Handled::Ready(Err(wire(error))),
    };
    let task = cx.background_executor().spawn(async move { job.run() });
    Handled::Later(cx.spawn(async move |cx| {
        let result = task.await.map_err(wire)?;
        let finished = cx.update(|cx| {
            store.update(cx, |store, cx| {
                store.apply_with(
                    |project| {
                        let Applied { response, undo } = result.finish(project)?;
                        let undo = undo.map(|undo| (undo.label, undo.inverse));
                        Ok::<_, ControlError>((response, undo))
                    },
                    cx,
                )
            })
        });
        finished.map_err(|error| {
            result.discard();
            wire(error)
        })
    }))
}

/// Applies one command through the store, with no probes read ahead.
fn edit_one(command: studio_control::Command, cx: &mut App) -> Reply {
    edit(Change::One(command), &AudioProbes::new(), cx)
}

fn state_error(error: studio_state::StateError) -> WireError {
    match error {
        studio_state::StateError::Project(error) => wire(ControlError::Project(error)),
        studio_state::StateError::NoPath => wire(ControlError::NoPath),
        error => WireError {
            code: studio_control::ErrorCode::Internal,
            message: error.to_string(),
        },
    }
}

/// What the app shows now: selection, panels, transport and engine health.
fn describe_ui(cx: &mut App) -> Response {
    let health = engine_health(cx);
    let theme = studio_ui::theme_status(cx);
    let app = AppState::global(cx);
    let workspace = app.workspace.read(cx);
    let project = app.project.read(cx).project();
    let engine = app.engine.read(cx).state();
    let current_pattern_name = project
        .pattern(workspace.current_pattern)
        .map(|pattern| pattern.name.clone());
    let open_panels = PANEL_ORDER
        .into_iter()
        .filter(|kind| workspace.panels.is_visible(*kind))
        .map(PanelSpec::from)
        .collect();
    Response::Ui(UiView {
        current_pattern: workspace.current_pattern,
        current_pattern_name,
        selected_channels: workspace.selected_channels.to_vec(),
        open_panels,
        play_mode: PlayModeSpec::from(workspace.play_mode),
        playing: engine.playing,
        playhead: engine.playhead,
        tempo_bpm: engine.tempo.0,
        record_armed: workspace.record_armed,
        record_filter: record_filter_view(
            workspace.record_filter,
            workspace.count_in,
            workspace.count_in_bars,
            crate::audio::settings(cx).record_offset_us,
        ),
        audio_editor_file: workspace.audio_editor_file.clone(),
        pitch_editor_file: workspace
            .pitch_editor_source
            .as_ref()
            .map(|source| source.path.clone()),
        engine: Some(health),
        theme: ThemeView {
            choice: ThemeSpec::from(theme.choice),
            shown: ThemeSpec::from(theme.shown),
        },
        performance: project
            .performance
            .enabled
            .then(|| launches(app.engine.read(cx))),
        ghost_notes: GhostNotesView {
            show: workspace.ghost_notes.show,
            hidden_channels: workspace.ghost_notes.hidden.iter().copied().collect(),
        },
        plugins: plugins_view(app.engine.read(cx).processors()),
    })
}

/// What performance mode plays and has queued.
fn launches(bridge: &EngineBridge) -> LaunchesView {
    let lanes = bridge.state().launch.lanes.iter().flatten();
    let mut tracks: Vec<_> = lanes
        .map(|lane| LaunchedTrackView {
            track: lane.track,
            scene: lane.playing.map(|playing| playing.scene),
            queued: lane.queued.map(|queued| QueuedLaunchView {
                scene: queued.scene,
                at: queued.at,
            }),
        })
        .collect();
    tracks.sort_unstable_by_key(|lane| lane.track);
    LaunchesView {
        recording: bridge.recording_launches(),
        tracks,
    }
}

/// Presses, releases, stops or records launch slots.
fn launch(
    action: LaunchAction,
    track: Option<PlaylistTrackId>,
    scene: Option<u8>,
    quantize: Option<LaunchQuantize>,
    cx: &mut App,
) -> Reply {
    let app = AppState::global(cx);
    let engine = app.engine.clone();
    let project = app.project.read(cx).project();
    // A take that ran when the mode was turned off can still be ended.
    if !project.performance.enabled && action != LaunchAction::EndRecord {
        return Err(PERFORMANCE_OFF.into());
    }
    if let Some(track) = track
        && project.track(track).is_none()
    {
        return Err(wire(explain(
            project,
            EditError::TrackNotFound(track).into(),
        )));
    }
    let target = || {
        let scene = scene.ok_or_else(|| wire(Invalid::NoScene.into()))?;
        if scene >= MAX_LAUNCH_SCENES {
            return Err(wire(Invalid::Scene(scene).into()));
        }
        Ok(match track {
            Some(track) => LaunchTarget::Slot { track, scene },
            None => LaunchTarget::Scene(scene),
        })
    };
    match action {
        LaunchAction::Press => {
            let target = target()?;
            if !engine.update(cx, |bridge, cx| bridge.launch(target, quantize, cx)) {
                return Err(NOT_LAUNCHED.into());
            }
        }
        LaunchAction::Release => {
            let target = target()?;
            engine.update(cx, |bridge, _| bridge.release_launch(target));
        }
        LaunchAction::Stop => {
            engine.update(cx, |bridge, _| bridge.stop_launches(track, quantize));
        }
        LaunchAction::Record => {
            engine.update(cx, |bridge, cx| bridge.record_launches(true, cx));
        }
        LaunchAction::EndRecord => {
            let clips = engine.update(cx, |bridge, cx| bridge.record_launches(false, cx));
            return Ok(Response::ClipsPlaced { clips });
        }
    }
    Ok(Response::Done)
}

fn plugins_view(host: &ProcessorHost) -> PluginsView {
    let mut crashed: Vec<_> = host
        .crashes()
        .map(|(key, reason)| CrashedPluginView {
            owner: key.into(),
            reason,
        })
        .collect();
    crashed.sort_by_key(|plugin| match plugin.owner {
        ProcessorOwner::Channel { channel } => (0, u64::from(channel.0)),
        ProcessorOwner::Effect { slot } => (1, slot.0),
    });
    PluginsView {
        sandbox_default: host.registry().sandbox_default(),
        crashed,
    }
}

fn live(command: LiveCommand, cx: &mut App) -> Reply {
    let app = AppState::global(cx);
    let engine = app.engine.clone();
    let workspace = app.workspace.clone();
    let project = app.project.read(cx).project();
    let check_pattern = |pattern| match project.pattern_index(pattern) {
        Some(_) => Ok(()),
        None => Err(wire(explain(
            project,
            EditError::PatternNotFound(pattern).into(),
        ))),
    };
    let check_channel = |channel| match project.channel(channel) {
        Some(_) => Ok(()),
        None => Err(wire(explain(
            project,
            EditError::ChannelNotFound(channel).into(),
        ))),
    };
    match command {
        LiveCommand::Play => engine.update(cx, |bridge, cx| bridge.play(cx)),
        LiveCommand::Stop => engine.update(cx, |bridge, _| bridge.send(EngineCommand::Stop)),
        LiveCommand::SetPosition { position } => engine.update(cx, |bridge, _| {
            bridge.send(EngineCommand::SetPosition(position));
        }),
        LiveCommand::SetPlayMode { mode } => {
            workspace.update(cx, |state, cx| {
                state.set_play_mode(PlayMode::from(mode), cx)
            });
        }
        LiveCommand::SelectPattern { pattern } => {
            check_pattern(pattern)?;
            workspace.update(cx, |state, cx| state.set_current_pattern(pattern, cx));
        }
        LiveCommand::ShowPanel { panel } => {
            workspace.update(cx, |state, cx| state.show_panel(PanelKind::from(panel), cx));
        }
        LiveCommand::SelectChannel { channel } => {
            check_channel(channel)?;
            workspace.update(cx, |state, cx| state.select_channel(channel, cx));
        }
        LiveCommand::OpenPianoRoll {
            channel,
            pattern,
            at,
            key,
        } => {
            if let Some(pattern) = pattern {
                check_pattern(pattern)?;
            }
            check_channel(channel)?;
            if key.is_some_and(|key| key > MAX_MIDI_KEY) {
                return Err(WireError::from(KEY_OUT_OF_RANGE));
            }
            workspace.update(cx, |state, cx| match at {
                Some(at) => state.open_piano_roll_at(pattern, channel, at, key, cx),
                None => state.open_piano_roll(pattern, channel, cx),
            });
        }
        LiveCommand::EditPattern {
            pattern,
            alternate,
            at,
        } => {
            check_pattern(pattern)?;
            workspace
                .update(cx, |state, cx| {
                    state.edit_pattern_at(pattern, alternate, at, cx)
                })
                .ok_or(WireError::from(NO_EDITOR))?;
        }
        LiveCommand::DescribeUi => return Ok(describe_ui(cx)),
        LiveCommand::Launch {
            action,
            track,
            scene,
            quantize,
        } => return launch(action, track, scene, quantize.map(Into::into), cx),
        LiveCommand::ReadVisualizer { slot, bands } => {
            let tap = app
                .engine
                .read(cx)
                .processors()
                .controller(studio_core::ProcessorKey::Effect(slot))
                .and_then(|controller| controller.visual_tap());
            return match tap {
                Some(tap) => visualizer_readout(slot, &tap, bands).map_err(wire),
                None if project.effect(slot).is_none() => Err(wire(explain(
                    project,
                    EditError::EffectNotFound(slot).into(),
                ))),
                None => Err(wire(studio_control::Invalid::NotVisualizer(slot.0).into())),
            };
        }
        LiveCommand::ReadEffectMeters { slot } => {
            let reading = app
                .engine
                .read(cx)
                .processors()
                .controller(studio_core::ProcessorKey::Effect(slot))
                .and_then(|controller| Some((controller.meters()?, controller.readout())));
            return match reading {
                Some((reading, readout)) => Ok(effect_meters_readout(slot, reading, readout)),
                None if project.effect(slot).is_none() => Err(wire(explain(
                    project,
                    EditError::EffectNotFound(slot).into(),
                ))),
                None => Err(wire(studio_control::Invalid::NoMeters(slot.0).into())),
            };
        }
        LiveCommand::OpenAudioEditor { path } => {
            check_sample_path(&path).map_err(|error| wire(error.into()))?;
            workspace.update(cx, |state, cx| state.open_audio_editor(path, None, cx));
        }
        LiveCommand::OpenPitchEditor { clip, path } => {
            let path = match (clip, path) {
                (Some(clip), None) => clip_voice(project, clip)
                    .map(|(file, _)| file)
                    .map_err(|error| wire(explain(project, error.into())))?,
                (None, Some(path)) => path,
                _ => return Err(wire(studio_control::Invalid::PitchSource.into())),
            };
            check_sample_path(&path).map_err(|error| wire(error.into()))?;
            let source = PitchSource { path, clip };
            workspace.update(cx, |state, cx| state.open_pitch_editor(source, cx));
        }
        LiveCommand::DumpScoreLog { minutes } => {
            return match studio_state::dump_score_log(minutes, Instant::now(), cx) {
                Ok((pattern, channel, notes)) => Ok(Response::ScoreLogDumped {
                    pattern,
                    channel,
                    notes,
                }),
                Err(ScoreDumpError::NoChannel) => Err(NO_SCORE_CHANNEL.into()),
                Err(ScoreDumpError::State(error)) => Err(state_error(error)),
            };
        }
        LiveCommand::SetEditPatternsIn {
            editor,
            scroll_to_position,
        } => {
            let target = match editor {
                PatternEditorSpec::Automatic => PatternEditTarget::Automatic,
                PatternEditorSpec::ChannelRack => PatternEditTarget::ChannelRack,
                PatternEditorSpec::PianoRoll => PatternEditTarget::PianoRoll,
            };
            workspace.update(cx, |state, cx| {
                state.set_edit_patterns_in(target, cx);
                if let Some(on) = scroll_to_position {
                    state.set_scroll_to_position(on, cx);
                }
            });
        }
        LiveCommand::SetRecordFilter {
            notes,
            audio,
            automation,
            quantize,
            loop_takes,
            punch,
            punch_start,
            punch_end,
            count_in,
            count_in_bars,
            latency_offset_us,
        } => {
            let mut filter = workspace.read(cx).record_filter;
            if let Some(mode) = punch {
                filter.punch = punch_from_spec(mode, punch_start, punch_end)?;
            }
            if count_in_bars.is_some_and(|bars| !COUNT_IN_BARS_RANGE.contains(&bars)) {
                return Err(COUNT_IN_OUT_OF_RANGE.into());
            }
            if latency_offset_us
                .is_some_and(|us| !studio_project::config::RECORD_OFFSET_US_RANGE.contains(&us))
            {
                return Err(OFFSET_OUT_OF_RANGE.into());
            }
            for (value, field) in [
                (notes, &mut filter.notes),
                (audio, &mut filter.audio),
                (automation, &mut filter.automation),
                (quantize, &mut filter.quantize),
                (loop_takes, &mut filter.loop_takes),
            ] {
                if let Some(value) = value {
                    *field = value;
                }
            }
            if !filter.any() {
                return Err(NOTHING_RECORDED.into());
            }
            if let Some(offset_us) = latency_offset_us {
                // Saved first: a failed request must change nothing.
                save_record_offset(offset_us).map_err(|error| wire(error.into()))?;
                let mut settings = crate::audio::settings(cx);
                settings.record_offset_us = offset_us;
                crate::audio::set_settings(settings, cx);
            }
            workspace.update(cx, |state, cx| {
                state.record_filter = filter;
                if let Some(on) = count_in {
                    state.count_in = on;
                }
                if let Some(bars) = count_in_bars {
                    state.count_in_bars = bars;
                }
                cx.notify();
            });
        }
        LiveCommand::SetGhostNotes {
            show,
            hidden_channels,
        } => {
            if let Some(hidden) = &hidden_channels {
                for channel in hidden {
                    check_channel(*channel)?;
                }
            }
            let hidden = hidden_channels.map(|channels| channels.into_iter().collect());
            workspace.update(cx, |state, cx| state.set_ghost_notes(show, hidden, cx));
        }
        LiveCommand::ReloadPlugin { owner } => {
            let key =
                hosted_plugin(project, owner).map_err(|error| wire(explain(project, error)))?;
            engine.update(cx, |bridge, cx| bridge.reload_processor(key, cx));
        }
        LiveCommand::SetSandboxDefault { on } => {
            crate::plugins::set_sandbox_default(on, cx).map_err(|error| wire(error.into()))?;
        }
        LiveCommand::SetTheme { theme } => {
            let choice = ThemeChoice::from(theme);
            // Saved first: a failed request must change nothing.
            save_theme(choice).map_err(|error| wire(error.into()))?;
            studio_ui::set_theme(choice, cx);
        }
    }
    Ok(Response::Done)
}

/// The recording options as `describe_ui` reports them.
fn record_filter_view(
    filter: RecordFilter,
    count_in: bool,
    count_in_bars: u8,
    offset_us: i32,
) -> RecordFilterView {
    RecordFilterView {
        notes: filter.notes,
        audio: filter.audio,
        automation: filter.automation,
        quantize: filter.quantize,
        loop_takes: filter.loop_takes,
        punch: match filter.punch {
            Punch::Off => PunchSpec::Off,
            Punch::Selection => PunchSpec::Selection,
            Punch::Range(range) => PunchSpec::Range {
                start: range.start,
                end: range.end,
            },
        },
        count_in,
        count_in_bars,
        latency_offset_us: offset_us,
    }
}

/// The punch a request asks for, refusing a missing or empty range.
fn punch_from_spec(
    mode: PunchModeSpec,
    start: Option<Tick>,
    end: Option<Tick>,
) -> Result<Punch, WireError> {
    Ok(match mode {
        PunchModeSpec::Off => Punch::Off,
        PunchModeSpec::Selection => Punch::Selection,
        PunchModeSpec::Range => match (start, end) {
            (Some(start), Some(end)) if start < end => {
                Punch::Range(studio_core::LoopRegion { start, end })
            }
            _ => return Err(EMPTY_PUNCH.into()),
        },
    })
}
