//! Open, save, export and the unsaved changes question.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use gpui::component::button::Button;
use gpui::component::dialog::DialogFooter;
use gpui::component::notification::Notification;
use gpui::component::progress::Progress;
use gpui::component::{Disableable as _, WindowExt as _};
use gpui::{App, Context, ParentElement as _, PathPromptOptions, Window};
use studio_core::PlayMode;
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{BitDepth, ExportOptions, export_wav_with_progress};
use studio_plugin::ProcessSetup;
use studio_project::{compile_offline_hosted, load_settings, save_settings};
use studio_state::AppState;

use super::config::*;
use super::types::{Pending, SaveTarget, Workspace};
use crate::components::dialogs::{self, UnsavedChoice};
use crate::keymap::Quit;
use crate::utils::{clear_recent_files, next_version, with_extension};
use crate::{config::APP_TITLE, menus};

/// Identifies export notifications, so the result replaces the progress.
struct ExportNotice;

fn notify_error(message: String, window: &mut Window, cx: &mut App) {
    tracing::warn!("{message}");
    window.push_notification(Notification::error(message), cx);
}

/// Folder offered by save dialogs: beside the project, else the home folder.
fn dialog_directory(path: Option<&Path>) -> PathBuf {
    path.and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// A file name for the project with another extension.
fn suggested_name(path: Option<&Path>, project: &str, extension: &str) -> String {
    let stem = path
        .and_then(Path::file_stem)
        .map_or_else(|| project.into(), |stem| stem.to_string_lossy());
    format!("{stem}.{extension}")
}

impl Workspace {
    /// Runs `next` now, or after asking what to do with unsaved changes.
    pub(super) fn request(&mut self, next: Pending, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_take(window, cx);
        if !AppState::global(cx).project.read(cx).is_dirty() {
            next.run(self, window, cx);
            return;
        }
        if window.has_active_dialog(cx) {
            // The palette or the sheet gives way. Any other dialog stays and
            // the request is dropped.
            if let Some(id) = self.transient.take() {
                window.close_dialog_by_id(id, cx);
            }
            if window.has_active_dialog(cx) {
                return;
            }
        }
        let workspace = cx.weak_entity();
        dialogs::unsaved(
            move |choice, window, cx| {
                let next = next.clone();
                let _ = workspace.update(cx, |this, cx| match choice {
                    UnsavedChoice::Save => {
                        this.save(SaveTarget::Current, Some(next), window, cx);
                    }
                    UnsavedChoice::Discard => next.run(this, window, cx),
                });
            },
            window,
            cx,
        );
    }

    /// Vetoes closing the window while there are unsaved changes, and routes
    /// Quit through the same question even when a dialog has the focus.
    pub(super) fn guard_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            workspace
                .update(cx, |this, cx| {
                    this.finish_take(window, cx);
                    if AppState::global(cx).project.read(cx).is_dirty() {
                        this.request(Pending::Quit, window, cx);
                        false
                    } else {
                        this.persist_settings(cx);
                        true
                    }
                })
                .unwrap_or(true)
        });
        let workspace = cx.weak_entity();
        let handle = window.window_handle();
        App::on_action(cx, move |_: &Quit, cx| {
            let workspace = workspace.clone();
            // The window is busy while it dispatches the action.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = workspace.update(cx, |this, cx| {
                        this.request(Pending::Quit, window, cx);
                    });
                });
            });
        });
    }

    /// Writes the browser width and open panels for the next launch.
    fn persist_settings(&self, cx: &App) {
        let panels = AppState::global(cx).workspace.read(cx).panels;
        let panels = self.restore.unwrap_or(panels);
        let result = load_settings().and_then(|mut settings| {
            settings.browser_width = self.browser_width;
            settings.panels = studio_core::DEFAULT_PANELS
                .iter()
                .map(|panel| panel.kind)
                .filter(|kind| panels.is_visible(*kind))
                .collect();
            save_settings(&settings)
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not save settings");
        }
    }

    pub(super) fn quit(&mut self, cx: &mut Context<Self>) {
        self.persist_settings(cx);
        cx.quit();
    }

    pub(super) fn refresh_recent(&self, cx: &mut Context<Self>) {
        match load_settings() {
            Ok(settings) => menus::install(&settings.recent_files, cx),
            Err(error) => tracing::warn!(%error, "could not read recent files"),
        }
    }

    pub(super) fn clear_recent(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = clear_recent_files() {
            notify_error(format!("{CLEAR_RECENT_FAILED}: {error}"), window, cx);
        }
        self.refresh_recent(cx);
    }

    pub(super) fn update_title(&self, window: &mut Window, cx: &mut Context<Self>) {
        let store = AppState::global(cx).project.read(cx);
        let dirty = store.is_dirty();
        let name = store.path().and_then(Path::file_stem).map_or_else(
            || store.project().meta.name.clone(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let mark = if dirty { DIRTY_MARK } else { "" };
        window.set_window_title(&format!("{name}{mark}{TITLE_SEPARATOR}{APP_TITLE}"));
        window.set_window_edited(dirty);
    }

    pub(super) fn pick_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(OPEN_PROMPT.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.open_then(path, false, None, window, cx);
                    }
                }
                Ok(Err(error)) => notify_error(format!("{DIALOG_FAILED}: {error}"), window, cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Opens a project, then starts the transport if asked.
    pub(super) fn open_then(
        &mut self,
        path: PathBuf,
        play: bool,
        mode: Option<PlayMode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.clone();
        let task = project.update(cx, |store, cx| store.open(path, cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(()) => this.start_playing(play, mode, cx),
                Err(error) => notify_error(format!("{OPEN_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }

    /// Asks about unsaved changes, then opens the bundled demo song.
    pub(super) fn open_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match studio_library::packs::demo_song() {
            Some(path) => self.request(Pending::OpenDemo(path), window, cx),
            None => window.push_notification(Notification::info(NO_DEMO), cx),
        }
    }

    /// Opens a project as an untitled copy, so Save asks for a fresh path.
    pub(super) fn open_project_copy(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = AppState::global(cx).project.clone();
        let task = project.update(cx, |store, cx| store.open(path, cx));
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(()) => {
                    project.update(cx, |store, cx| store.forget_path(cx));
                    this.update_title(window, cx);
                }
                Err(error) => notify_error(format!("{OPEN_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }

    pub(super) fn open_recent(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recent = load_settings()
            .ok()
            .and_then(|settings| settings.recent_files.into_iter().nth(index));
        match recent {
            Some(path) => self.request(Pending::Open(path), window, cx),
            None => window.push_notification(Notification::info(NO_RECENT), cx),
        }
    }

    pub(super) fn save(
        &mut self,
        target: SaveTarget,
        then: Option<Pending>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = AppState::global(cx).project.read(cx);
        let current = store.path().map(Path::to_path_buf);
        match (target, &current) {
            (SaveTarget::Current, Some(path)) => self.write(path.clone(), then, window, cx),
            (SaveTarget::NewVersion, Some(path)) => {
                let next = next_version(path, Path::exists);
                self.write(next, then, window, cx);
            }
            _ => {
                let name = suggested_name(None, &store.project().meta.name, PROJECT_EXTENSION);
                let name = current.as_deref().map_or(name, |path| {
                    suggested_name(Some(path), "", PROJECT_EXTENSION)
                });
                let directory = dialog_directory(current.as_deref());
                let picked = cx.prompt_for_new_path(&directory, Some(&name));
                cx.spawn_in(window, async move |this, cx| {
                    let result = picked.await;
                    let _ = this.update_in(cx, |this, window, cx| match result {
                        Ok(Ok(Some(path))) => {
                            let path = with_extension(path, PROJECT_EXTENSION);
                            this.write(path, then, window, cx);
                        }
                        Ok(Err(error)) => {
                            notify_error(format!("{DIALOG_FAILED}: {error}"), window, cx);
                        }
                        _ => {}
                    });
                })
                .detach();
            }
        }
    }

    pub(super) fn write(
        &mut self,
        path: PathBuf,
        then: Option<Pending>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let panels = app.workspace.read(cx).panels;
        let panels = self.restore.unwrap_or(panels);
        let engine = app.engine.clone();
        let task = project.update(cx, |store, cx| {
            store.sync_panel_visibility(|kind| panels.is_visible(kind));
            engine.update(cx, |bridge, _| {
                store.sync_processor_blobs(bridge.processors_mut());
            });
            store.save(Some(path), cx)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                // Asks again if the project changed while it was being written.
                Ok(()) => {
                    if let Some(next) = then {
                        this.request(next, window, cx);
                    }
                }
                Err(error) => notify_error(format!("{SAVE_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }

    pub(super) fn export(
        &mut self,
        bit_depth: BitDepth,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.exporting {
            window.push_notification(Notification::info(EXPORT_BUSY), cx);
            return;
        }
        if AppState::global(cx)
            .project
            .read(cx)
            .project()
            .playlist
            .clips
            .is_empty()
        {
            window.push_notification(Notification::warning(EXPORT_EMPTY), cx);
            return;
        }
        let store = AppState::global(cx).project.read(cx);
        let current = store.path().map(Path::to_path_buf);
        let name = suggested_name(
            current.as_deref(),
            &store.project().meta.name,
            WAV_EXTENSION,
        );
        let picked = cx.prompt_for_new_path(&dialog_directory(current.as_deref()), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(path))) => {
                    let path = with_extension(path, WAV_EXTENSION);
                    this.export_to(path, bit_depth, window, cx);
                }
                Ok(Err(error)) => notify_error(format!("{DIALOG_FAILED}: {error}"), window, cx),
                _ => {}
            });
        })
        .detach();
    }

    /// Renders the song as it is now to `path` in the background.
    pub(super) fn export_to(
        &mut self,
        path: PathBuf,
        bit_depth: BitDepth,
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
        let samples = app.samples.read(cx);
        let missing = project
            .samples
            .iter()
            .filter(|sample| samples.buffer(sample.id).is_none())
            .count();
        let bridge = app.engine.read(cx);
        let rate = bridge.sample_rate();
        // The export renders on its own engine, so it gets its own instances.
        let setup = ProcessSetup {
            sample_rate: rate,
            max_block_frames: MAX_BLOCK_FRAMES,
        };
        let registry = Arc::clone(bridge.processors().registry());
        // The host keeps the plugin controllers on this thread until the
        // render ends, so plugins shut down where they were created.
        let (song, processors, host) =
            compile_offline_hosted(project, samples.pool(), registry, setup);
        if missing > 0 {
            let message = format!("{EXPORT_MISSING}: {missing}");
            window.push_notification(Notification::warning(message), cx);
        }
        self.exporting = true;
        let permille = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));
        open_export_dialog(&permille, &cancel, window, cx);
        let options = ExportOptions { bit_depth };
        let target = path.clone();
        let task = {
            let (permille, cancel) = (Arc::clone(&permille), Arc::clone(&cancel));
            cx.background_executor().spawn(async move {
                export_wav_with_progress(&song, processors, rate, &options, &target, |fraction| {
                    permille.store((fraction * PERMILLE_SCALE) as u32, Ordering::Relaxed);
                    if cancel.load(Ordering::Relaxed) {
                        ControlFlow::Break(())
                    } else {
                        ControlFlow::Continue(())
                    }
                })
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
            drop(host);
            let _ = this.update_in(cx, |this, window, cx| {
                this.exporting = false;
                window.close_dialog(cx);
                let notice = match result {
                    Ok(Some(report)) => {
                        tracing::info!(
                            frames = report.frames,
                            peak = report.peak,
                            path = %path.display(),
                            "exported"
                        );
                        Notification::success(format!("{EXPORTED} {}", path.display()))
                    }
                    Ok(None) => Notification::info(EXPORT_CANCELLED),
                    Err(error) => {
                        tracing::warn!(%error, "export failed");
                        let _ = std::fs::remove_file(&path);
                        Notification::error(format!("{EXPORT_FAILED}: {error}"))
                    }
                };
                window.push_notification(notice.id::<ExportNotice>().autohide(true), cx);
            });
        })
        .detach();
    }
}

/// A modal progress bar with a Cancel button that sets `cancel`.
fn open_export_dialog(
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
