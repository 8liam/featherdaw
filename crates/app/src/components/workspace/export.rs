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
    Task, Window, div,
};
use studio_control::{
    AudioFormatSpec, BitDepthSpec, ControlError, RangeSpec, RenderOptions, ResampleModeSpec,
    ResampleSourceSpec, ResampleSpec, Response, StemSettings, check_plugins, decode_samples,
    extension_of, plan_stems, render_song_file, resolve_range, source_project, stem_options,
};
use studio_core::Project;
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportReport, RenderRange};
use studio_plugin::ProcessSetup;
use studio_project::compile_offline_hosted;
use studio_state::AppState;
use studio_state::actions::{ResampleSource, ResampleToAudio};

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

/// One button per option, the chosen one selected; clicking one stores it
/// with `set`.
pub(super) fn choices<D: 'static, T: Copy + PartialEq + 'static>(
    id: &'static str,
    options: &'static [(T, &'static str)],
    current: T,
    draft: &Entity<D>,
    set: fn(&mut D, T),
) -> Vec<Button> {
    options
        .iter()
        .enumerate()
        .map(|(index, (value, label))| {
            let (draft, value) = (draft.clone(), *value);
            Button::new((id, index))
                .label(*label)
                .small()
                .selected(current == value)
                .on_click(move |_, window, cx| {
                    draft.update(cx, |choice, _| set(choice, value));
                    window.refresh();
                })
        })
        .collect()
}

/// The result notice: where it went, and the master's loudness.
fn exported_notice(target: &std::path::Path, report: &ExportReport) -> String {
    let mut text = format!("{EXPORTED} {}", target.display());
    if let Some(lufs) = report.loudness.integrated_lufs {
        text.push_str(&format!(", {lufs:.1} {EXPORT_LUFS}"));
    }
    if let Some(peak) = report.loudness.true_peak_dbtp {
        text.push_str(&format!(", {peak:.1} {EXPORT_DBTP}"));
    }
    text
}

/// A row of an options dialog: a label and its controls.
pub(super) fn row(label: &'static str, controls: impl IntoIterator<Item = Button>) -> gpui::Div {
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
        let project = AppState::global(cx).project.read(cx).project();
        let playlist = &project.playlist;
        if playlist.clips.is_empty() && project.patterns.is_empty() {
            window.push_notification(Notification::warning(EXPORT_EMPTY), cx);
            return;
        }
        let has_region = playlist.loop_region.is_some();
        // An empty playlist still has patterns to export one by one.
        let pattern_only = playlist.clips.is_empty();
        let draft: Entity<ExportChoice> = cx.new(|_| ExportChoice {
            format,
            pattern: pattern_only,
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
            let formats = choices(
                "export-format",
                &EXPORT_FORMATS,
                choice.format,
                &draft,
                |c, v| {
                    c.format = v;
                },
            );
            let rates = choices(
                "export-rate",
                &EXPORT_RATES,
                choice.sample_rate,
                &draft,
                |c, v| {
                    c.sample_rate = v;
                },
            );
            let bitrates = choices(
                "export-bitrate",
                &EXPORT_BITRATES,
                choice.mp3_kbps,
                &draft,
                |c, v| c.mp3_kbps = v,
            );
            let tails = choices("export-tail", &EXPORT_TAILS, choice.tail, &draft, |c, v| {
                c.tail = v;
            });
            let levels = choices(
                "export-level",
                &EXPORT_LEVELS,
                choice.level,
                &draft,
                |c, v| {
                    c.level = v;
                },
            );
            let is_mp3 = choice.format == ExportFormat::Mp3;
            let start = workspace.clone();
            dialog
                .title(EXPORT_TITLE)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(row(EXPORT_FORMAT, formats))
                        .child(row(EXPORT_RATE, rates))
                        .children(is_mp3.then(|| row(EXPORT_BITRATE, bitrates)))
                        .child(row(EXPORT_TAIL, tails))
                        .child(row(EXPORT_LEVEL, levels))
                        .child(
                            Checkbox::new("export-pattern")
                                .label(EXPORT_PATTERN_ONLY)
                                .checked(choice.pattern)
                                .on_click(set(&draft, |choice, on| choice.pattern = on)),
                        )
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
                        )
                        .child(
                            Checkbox::new("export-dither")
                                .label(EXPORT_DITHER)
                                .checked(choice.dither)
                                .on_click(set(&draft, |choice, on| choice.dither = on)),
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
        let engine_rate = app.engine.read(cx).sample_rate();
        let current_pattern = app.workspace.read(cx).current_pattern;
        let (format, bit_depth) = choice.format.spec();
        let options = RenderOptions {
            format,
            bit_depth,
            tail: choice.tail,
            mp3_kbps: choice.mp3_kbps,
            dither: choice.dither,
            level: choice.level,
            pattern: choice.pattern.then_some(current_pattern),
            ..RenderOptions::new(choice.sample_rate.unwrap_or(engine_rate))
        };
        let project = match source_project(app.project.read(cx).project(), &options) {
            Ok(project) => project,
            Err(error) => {
                notify_error(format!("{EXPORT_FAILED}: {error}"), window, cx);
                return;
            }
        };
        let project = project.as_ref();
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
        if AppState::global(cx).engine.read(cx).analyzing() {
            // The render needs the file, and would analyze it on this thread.
            notify_error(EXPORT_ANALYZING.to_owned(), window, cx);
            return;
        }
        let app = AppState::global(cx);
        let samples = app.samples.read(cx);
        let bridge = app.engine.read(cx);
        // Loaded samples are at the engine rate; another rate decodes them
        // again, on this thread.
        let redecoded = (options.sample_rate != bridge.sample_rate())
            .then(|| {
                jobs.first()
                    .map(|job| decode_samples(&job.project, options.sample_rate))
            })
            .flatten();
        let missing = match &redecoded {
            Some((_, skipped)) => skipped.len(),
            None => jobs.first().map_or(0, |job| {
                job.project
                    .samples
                    .iter()
                    .filter(|sample| samples.buffer(sample.id).is_none())
                    .count()
            }),
        };
        let pool = redecoded.as_ref().map_or(samples.pool(), |(pool, _)| pool);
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
                let (song, processors, host) =
                    compile_offline_hosted(&job.project, pool, Arc::clone(&registry), setup);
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
                // The master renders first; the stems after it take its gain.
                let mut master: Option<ExportReport> = None;
                let mut stem = None;
                for (index, (path, song, processors)) in compiled.into_iter().enumerate() {
                    let options = stem.as_ref().unwrap_or(&options);
                    let report =
                        render_song_file(&song, processors, &path, options, range, |fraction| {
                            let overall = (index as f32 + fraction) / count;
                            permille.store((overall * PERMILLE_SCALE) as u32, Ordering::Relaxed);
                            if cancel.load(Ordering::Relaxed) {
                                ControlFlow::Break(())
                            } else {
                                ControlFlow::Continue(())
                            }
                        })?;
                    let Some(report) = report else {
                        return Ok::<_, ControlError>(None);
                    };
                    if master.is_none() {
                        stem = Some(stem_options(options, &report));
                        master = Some(report);
                    }
                }
                Ok(master)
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
            let result = task.await.and_then(|report| {
                hosts.iter().try_for_each(check_plugins)?;
                Ok(report)
            });
            done.store(true, Ordering::Relaxed);
            drop(hosts);
            let _ = this.update_in(cx, |this, window, cx| {
                this.exporting = false;
                window.close_dialog(cx);
                let notice = match result {
                    Ok(Some(report)) => {
                        tracing::info!(path = %target.display(), ?report, "exported");
                        Notification::success(exported_notice(&target, &report))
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
        report_failure(task, CONSOLIDATE_FAILED, window, cx);
    }

    /// Resamples a channel or mixer track into the `Rendered` folder beside
    /// the project, over the loop region when there is one.
    pub(super) fn resample(
        &mut self,
        action: &ResampleToAudio,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dir) = crate::bounce::consolidate_dir(cx) else {
            window.push_notification(Notification::warning(RESAMPLE_UNSAVED), cx);
            return;
        };
        let looped = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .loop_region
            .is_some();
        let spec = ResampleSpec {
            source: match action.source {
                ResampleSource::Channel(channel) => ResampleSourceSpec::Channel { channel },
                ResampleSource::MixerTrack(track) => ResampleSourceSpec::MixerTrack { track },
            },
            range: if looped {
                RangeSpec::LoopRegion
            } else {
                RangeSpec::Song
            },
            mode: if action.replace {
                ResampleModeSpec::Replace
            } else {
                ResampleModeSpec::Place
            },
            track: None,
            name: None,
            dir: None,
            sample_rate: None,
            tail: None,
        };
        let task = crate::bounce::resample(spec, dir, cx);
        report_failure(task, RESAMPLE_FAILED, window, cx);
    }
}

/// Shows `failed` and the reason if the bounce does not work out.
fn report_failure(
    task: Task<Result<Response, ControlError>>,
    failed: &'static str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        let _ = this.update_in(cx, |_, window, cx| match result {
            Ok(_) => {}
            Err(error) => notify_error(format!("{failed}: {error}"), window, cx),
        });
    })
    .detach();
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
