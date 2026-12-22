//! Consolidate and pattern bounce in the running app.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Task};
use studio_control::config::{CONSOLIDATE_DIR, CONSOLIDATE_LABEL};
use studio_control::{
    Applied, Bounce, ControlError, Rendered, ResampleSpec, Response, TailSpec, check_plugins,
    consolidate_options, plan_consolidation, plan_resample, render_song_file,
};
use studio_core::{ClipId, Project};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_plugin::ProcessSetup;
use studio_project::compile_offline_hosted;
use studio_state::AppState;

/// Time between looks at whether a file is still being analyzed.
const ANALYSIS_POLL: Duration = Duration::from_millis(100);

/// `Rendered` beside the project file, or `None` while it is unsaved.
pub(crate) fn consolidate_dir(cx: &App) -> Option<PathBuf> {
    AppState::global(cx).project.read(cx).rendered_dir()
}

/// Renders `clips` through the app's processors and samples into `dir`,
/// then swaps them for one audio clip as one undo step. The file is removed
/// again if the swap fails.
pub(crate) fn consolidate(
    clips: Vec<ClipId>,
    dir: PathBuf,
    tail: TailSpec,
    cx: &mut App,
) -> Task<Result<Response, ControlError>> {
    let plan_dir = dir.clone();
    render_and_place(
        move |project| plan_consolidation(project, &clips, &plan_dir),
        dir,
        tail,
        cx,
    )
}

/// Renders the song, a mixer track or a channel through the app's
/// processors and samples into `dir`, then places the file or puts it in the
/// place of its source, as `spec` asks, as one undo step.
pub(crate) fn resample(
    spec: ResampleSpec,
    dir: PathBuf,
    cx: &mut App,
) -> Task<Result<Response, ControlError>> {
    let (plan_dir, tail) = (dir.clone(), spec.tail());
    render_and_place(
        move |project| plan_resample(project, &spec, &plan_dir),
        dir,
        tail,
        cx,
    )
}

/// Renders the pattern of `spec` through the app's processors and samples
/// into `dir`, then places it as one audio clip as one undo step. The
/// pattern and its clips stay. Only the Unix control socket calls it.
#[cfg(unix)]
pub(crate) fn bounce_pattern(
    spec: studio_control::BouncePatternSpec,
    dir: PathBuf,
    cx: &mut App,
) -> Task<Result<Response, ControlError>> {
    let plan_dir = dir.clone();
    render_and_place(
        move |project| {
            studio_control::plan_pattern_bounce(
                project,
                spec.pattern,
                spec.track,
                spec.start,
                &plan_dir,
            )
        },
        dir,
        spec.tail.unwrap_or_default(),
        cx,
    )
}

/// Plans with `plan` against the live project, renders at the engine rate
/// and applies the plan.
fn render_and_place<B: Bounce>(
    plan: impl FnOnce(&Project) -> Result<B, ControlError> + 'static,
    dir: PathBuf,
    tail: TailSpec,
    cx: &mut App,
) -> Task<Result<Response, ControlError>> {
    let app = AppState::global(cx);
    if app.engine.read(cx).analyzing() {
        // The render needs the file, and would analyze it on this thread.
        let engine = app.engine.clone();
        return cx.spawn(async move |cx| {
            while cx.update(|cx| engine.read(cx).analyzing()) {
                cx.background_executor().timer(ANALYSIS_POLL).await;
            }
            cx.update(|cx| render_and_place(plan, dir, tail, cx))
                .await
        });
    }
    let store = app.project.clone();
    let engine = app.engine.clone();
    store.update(cx, |store, cx| {
        engine.update(cx, |bridge, _| {
            store.sync_processor_blobs(bridge.processors_mut());
        });
    });
    let app = AppState::global(cx);
    let plan = match plan(app.project.read(cx).project()) {
        Ok(plan) => plan,
        Err(error) => return Task::ready(Err(error)),
    };
    let bridge = app.engine.read(cx);
    let rate = bridge.sample_rate();
    let setup = ProcessSetup {
        sample_rate: rate,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::clone(bridge.processors().registry());
    // The host keeps plugin controllers on this thread until the render ends.
    let (song, processors, host) = compile_offline_hosted(
        &plan.song().project,
        app.samples.read(cx).pool(),
        registry,
        setup,
    );
    let options = consolidate_options(plan.song(), rate, tail);
    let (path, range) = (plan.song().path.clone(), plan.song().range);
    let render = cx.background_executor().spawn(async move {
        std::fs::create_dir_all(&dir).map_err(|source| ControlError::Io { path: dir, source })?;
        render_song_file(&song, processors, &path, &options, Some(range), |_| {
            ControlFlow::Continue(())
        })
    });
    cx.spawn(async move |cx| {
        let rendered = render.await;
        let plugins = check_plugins(&host);
        drop(host);
        // Progress never stops this render, so a report always comes back.
        let report = rendered?.unwrap_or_default();
        if let Err(error) = plugins {
            let _ = std::fs::remove_file(&plan.song().path);
            return Err(error);
        }
        let rendered = Rendered {
            frames: report.frames,
            peak: report.peak,
            sample_rate: rate,
        };
        let applied = cx.update(|cx| {
            store.update(cx, |store, cx| {
                store.apply_with(
                    |project| {
                        let Applied { response, undo } = plan.apply(project, rendered)?;
                        let undo = undo.map(|undo| (undo.label, undo.inverse));
                        Ok::<_, ControlError>((response, undo))
                    },
                    cx,
                )
            })
        });
        if applied.is_err() {
            let _ = std::fs::remove_file(&plan.song().path);
        }
        applied
    })
}
