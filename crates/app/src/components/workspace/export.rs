//! The export options dialog and rendering the song, or one file per mixer
//! track, to WAV, FLAC, MP3 or Ogg.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::dialog::DialogFooter;
use gpui::component::notification::Notification;
use gpui::component::progress::Progress;
use gpui::component::{Disableable as _, Selectable as _, Sizable as _, WindowExt as _};
use gpui::{
    App, AppContext as _, Context, Entity, ParentElement as _, PathPromptOptions, Styled as _,
    Window, div,
};
use studio_control::{
    AudioFormatSpec, BitDepthSpec, ControlError, RangeSpec, RenderOptions, StemSettings,
    extension_of, plan_stems, render_song_file, resolve_range,
};
use studio_core::Project;
use studio_engine::RenderRange;
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_plugin::ProcessSetup;
use studio_project::compile_offline_hosted;
use studio_state::AppState;

use super::config::*;
use super::files::{dialog_directory, notify_error, suggested_name};
use super::types::{ExportChoice, ExportFormat, Workspace};
use crate::utils::with_extension;

/// Identifies export notifications, so the result replaces the progress.
struct ExportNotice;

impl ExportFormat {
    /// File format and sample format.
    fn spec(self) -> (AudioFormatSpec, BitDepthSpec) {
        match self {
            Self::Wav16 => (AudioFormatSpec::Wav, BitDepthSpec::Pcm16),
            Self::Wav24 => (AudioFormatSpec::Wav, BitDepthSpec::Pcm24),
            Self::WavFloat => (AudioFormatSpec::Wav, BitDepthSpec::Float32),
            Self::Flac16 => (AudioFormatSpec::Flac, BitDepthSpec::Pcm16),
            Self::Flac24 => (AudioFormatSpec::Flac, BitDepthSpec::Pcm24),
            Self::Mp3 => (AudioFormatSpec::Mp3, BitDepthSpec::Pcm16),
            Self::Ogg => (AudioFormatSpec::Ogg, BitDepthSpec::Pcm16),
        }
    }

    fn extension(self) -> &'static str {
        extension_of(self.spec().0)
    }
}

/// One file to render: where, and the project copy to render into it.
struct Job {
    path: PathBuf,
    project: Project,
}

/// A row of the options dialog: a label and its controls.
fn row(label: &'static str, controls: impl IntoIterator<Item = Button>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(label)
        .child(div().flex().flex_wrap().gap_1().children(controls))
}

impl Workspace {
    /// Opens the export options, with `format` chosen.
    pub(super) fn export(
        &mut self,
        format: ExportFormat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.exporting {
            window.push_notification(Notification::info(EXPORT_BUSY), cx);
            return;
        }
        let playlist = &AppState::global(cx).project.read(cx).project().playlist;
        if playlist.clips.is_empty() {
            window.push_notification(Notification::warning(EXPORT_EMPTY), cx);
            return;
        }
        let has_region = playlist.loop_region.is_some();
        let draft: Entity<ExportChoice> = cx.new(|_| ExportChoice {
            format,
            ..ExportChoice::default()
        });
        let workspace = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let choice = *draft.read(cx);
            let set = |draft: &Entity<ExportChoice>, change: fn(&mut ExportChoice, bool)| {
                let draft = draft.clone();
                move |checked: &bool, window: &mut Window, cx: &mut App| {
                    draft.update(cx, |choice, _| change(choice, *checked));
                    window.refresh();
                }
            };
            let formats = EXPORT_FORMATS
                .iter()
                .enumerate()
                .map(|(index, (format, label))| {
                    let (draft, format) = (draft.clone(), *format);
                    Button::new(("export-format", index))
                        .label(*label)
                        .small()
                        .selected(choice.format == format)
                        .on_click(move |_, window, cx| {
                            draft.update(cx, |choice, _| choice.format = format);
                            window.refresh();
                        })
                });
            let tails = EXPORT_TAILS
                .iter()
                .enumerate()
                .map(|(index, (tail, label))| {
                    let (draft, tail) = (draft.clone(), *tail);
                    Button::new(("export-tail", index))
                        .label(*label)
                        .small()
                        .selected(choice.tail == tail)
                        .on_click(move |_, window, cx| {
                            draft.update(cx, |choice, _| choice.tail = tail);
                            window.refresh();
                        })
                });
            let start = workspace.clone();
            dialog
                .title(EXPORT_TITLE)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(row(EXPORT_FORMAT, formats))
                        .child(row(EXPORT_TAIL, tails))
                        .child(
                            Checkbox::new("export-loop")
                                .label(EXPORT_LOOP_ONLY)
                                .checked(choice.loop_region && has_region)
                                .disabled(!has_region)
                                .on_click(set(&draft, |choice, on| choice.loop_region = on)),
                        )
                        .child(
                            Checkbox::new("export-stems")
                                .label(EXPORT_STEMS)
                                .checked(choice.stems)
                                .on_click(set(&draft, |choice, on| choice.stems = on)),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("export-options-cancel")
                                .label(EXPORT_CANCEL)
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("export-options-start")
                                .primary()
                                .label(EXPORT_START)
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = start.update(cx, |this, cx| {
                                        this.pick_export_target(choice, window, cx);
                                    });
                                }),
                        ),
                )
        });
    }

    /// Asks for the file, or for stems the folder, then exports.
    fn pick_export_target(
        &mut self,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = AppState::global(cx).project.read(cx);
        let current = store.path().map(std::path::Path::to_path_buf);
        if choice.stems {
            let picked = cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some(EXPORT_FOLDER_PROMPT.into()),
            });
            cx.spawn_in(window, async move |this, cx| {
                let result = picked.await;
                let _ = this.update_in(cx, |this, window, cx| match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(dir) = paths.into_iter().next() {
                            this.export_to(dir, choice, window, cx);
                        }
                    }
                    Ok(Err(error)) => notify_error(format!("{DIALOG_FAILED}: {error}"), window, cx),
                    _ => {}
                });
            })
            .detach();
            return;
        }
        let extension = choice.format.extension();
        let name = suggested_name(current.as_deref(), &store.project().meta.name, extension);
        let picked = cx.prompt_for_new_path(&dialog_directory(current.as_deref()), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(path))) => {
                    this.export_to(with_extension(path, extension), choice, window, cx);
                }
                Ok(Err(error)) => notify_error(format!("{DIALOG_FAILED}: {error}"), window, cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Renders the song as it is now in the background: to the file
    /// `target`, or with `choice.stems` one file per mixer track into the
    /// folder `target`.
    pub(super) fn export_to(
        &mut self,
        target: PathBuf,
        choice: ExportChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = AppState::global(cx);
        let store = app.project.clone();
        let engine = app.engine.clone();
        store.update(cx, |store, cx| {
            engine.update(cx, |bridge, _| {
                store.sync_processor_blobs(bridge.processors_mut());
            });
        });
        let app = AppState::global(cx);
        let project = app.project.read(cx).project();
        let rate = app.engine.read(cx).sample_rate();
        let (format, bit_depth) = choice.format.spec();
        let options = RenderOptions {
            format,
            bit_depth,
            tail: choice.tail,
            ..RenderOptions::new(rate)
        };
        let range = match choice.loop_region {
            true => resolve_range(project, RangeSpec::LoopRegion).ok().flatten(),
            false => None,
        };
        let jobs = match choice.stems {
            true => {
                let settings = StemSettings {
                    dir: target.clone(),
                    name: project.meta.name.clone(),
                    options: options.clone(),
                };
                plan_stems(project, &settings)
                    .into_iter()
                    .map(|job| Job {
                        path: job.path,
                        project: job.project,
                    })
                    .collect()
            }
            false => vec![Job {
                path: target.clone(),
                project: project.clone(),
            }],
        };
        self.run_export(jobs, options, range, target, window, cx);
    }

    fn run_export(
        &mut self,
        jobs: Vec<Job>,
        options: RenderOptions,
        range: Option<RenderRange>,
        target: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = AppState::global(cx);
        let samples = app.samples.read(cx);
        let missing = jobs.first().map_or(0, |job| {
            job.project
                .samples
                .iter()
                .filter(|sample| samples.buffer(sample.id).is_none())
                .count()
        });
        let bridge = app.engine.read(cx);
        // The export renders on its own engine, so it gets its own instances.
        let setup = ProcessSetup {
            sample_rate: options.sample_rate,
            max_block_frames: MAX_BLOCK_FRAMES,
        };
        let registry = Arc::clone(bridge.processors().registry());
        // The hosts keep the plugin controllers on this thread until the
        // render ends, so plugins shut down where they were created.
        let mut hosts = Vec::with_capacity(jobs.len());
        let compiled: Vec<_> = jobs
            .into_iter()
            .map(|job| {
                let (song, processors, host) = compile_offline_hosted(
                    &job.project,
                    samples.pool(),
                    Arc::clone(&registry),
                    setup,
                );
                hosts.push(host);
                (job.path, song, processors)
            })
            .collect();
        if missing > 0 {
            let message = format!("{EXPORT_MISSING}: {missing}");
            window.push_notification(Notification::warning(message), cx);
        }
        self.exporting = true;
        let permille = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        open_progress_dialog(&permille, &cancel, window, cx);
        let paths: Vec<PathBuf> = compiled.iter().map(|(path, ..)| path.clone()).collect();
        let task = {
            let (permille, cancel) = (Arc::clone(&permille), Arc::clone(&cancel));
            cx.background_executor().spawn(async move {
                let count = compiled.len().max(1) as f32;
                let mut written = 0;
                for (index, (path, song, processors)) in compiled.into_iter().enumerate() {
                    let report =
                        render_song_file(&song, processors, &path, &options, range, |fraction| {
                            let overall = (index as f32 + fraction) / count;
                            permille.store((overall * PERMILLE_SCALE) as u32, Ordering::Relaxed);
                            if cancel.load(Ordering::Relaxed) {
                                ControlFlow::Break(())
                            } else {
                                ControlFlow::Continue(())
                            }
                        })?;
                    if report.is_none() {
                        return Ok::<_, ControlError>(None);
                    }
                    written += 1;
                }
                Ok(Some(written))
            })
        };
        let executor = cx.background_executor().clone();
        let ticker_done = Arc::clone(&done);
        cx.spawn_in(window, async move |this, cx| {
            while !ticker_done.load(Ordering::Relaxed) {
                executor
                    .timer(Duration::from_millis(EXPORT_REFRESH_MS))
                    .await;
                if this.update_in(cx, |_, window, _| window.refresh()).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            done.store(true, Ordering::Relaxed);
            drop(hosts);
            let _ = this.update_in(cx, |this, window, cx| {
                this.exporting = false;
                window.close_dialog(cx);
                let notice = match result {
                    Ok(Some(files)) => {
                        tracing::info!(files, path = %target.display(), "exported");
                        Notification::success(format!("{EXPORTED} {}", target.display()))
                    }
                    Ok(None) => Notification::info(EXPORT_CANCELLED),
                    Err(error) => {
                        tracing::warn!(%error, "export failed");
                        for path in &paths {
                            let _ = std::fs::remove_file(path);
                        }
                        Notification::error(format!("{EXPORT_FAILED}: {error}"))
                    }
                };
                window.push_notification(notice.id::<ExportNotice>().autohide(true), cx);
            });
        })
        .detach();
    }
}

impl Workspace {
    /// Consolidates `clips` into the `Rendered` folder beside the project.
    pub(super) fn consolidate(
        &mut self,
        clips: Vec<studio_core::ClipId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dir) = crate::bounce::consolidate_dir(cx) else {
            window.push_notification(Notification::warning(CONSOLIDATE_UNSAVED), cx);
            return;
        };
        let task = crate::bounce::consolidate(clips, dir, studio_control::TailSpec::Leave, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |_, window, cx| match result {
                Ok(_) => {}
                Err(error) => notify_error(format!("{CONSOLIDATE_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }
}

/// A modal progress bar with a Cancel button that sets `cancel`.
fn open_progress_dialog(
    permille: &Arc<AtomicU32>,
    cancel: &Arc<AtomicBool>,
    window: &mut Window,
    cx: &mut App,
) {
    let (permille, cancel) = (Arc::clone(permille), Arc::clone(cancel));
    window.open_dialog(cx, move |dialog, _, _| {
        let cancelled = cancel.load(Ordering::Relaxed);
        let flag = Arc::clone(&cancel);
        let value = permille.load(Ordering::Relaxed) as f32 / PERMILLE_SCALE * 100.0;
        dialog
            .title(EXPORTING)
            .child(Progress::new("export-progress").value(value))
            .close_button(false)
            .overlay_closable(false)
            .keyboard(false)
            .footer(
                DialogFooter::new().child(
                    Button::new("export-cancel")
                        .label(if cancelled {
                            EXPORT_CANCELLING
                        } else {
                            EXPORT_CANCEL
                        })
                        .disabled(cancelled)
                        .on_click(move |_, _, _| flag.store(true, Ordering::Relaxed)),
                ),
            )
    });
}
