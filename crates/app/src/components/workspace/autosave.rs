//! Periodic backup snapshots and startup recovery.

use std::path::PathBuf;
use std::time::Duration;

use gpui::component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::DialogFooter,
};
use gpui::{Context, ParentElement as _, Window};
use studio_core::PlayMode;
use studio_state::AppState;

use super::config::*;
use super::types::Workspace;

impl Workspace {
    pub(super) fn schedule_autosave(
        &self,
        directory: PathBuf,
        interval: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                executor.timer(interval).await;
                let Ok(snapshot) = this.update_in(cx, |this, window, cx| {
                    if window.has_active_dialog(cx) {
                        return None;
                    }
                    let app = AppState::global(cx);
                    let project = app.project.clone();
                    let engine = app.engine.clone();
                    let panels = this.restore.unwrap_or(app.workspace.read(cx).panels);
                    project.update(cx, |store, cx| {
                        if !store.is_dirty() {
                            return None;
                        }
                        store.sync_panel_visibility(|kind| panels.is_visible(kind));
                        engine.update(cx, |bridge, _| {
                            store.sync_processor_blobs(bridge.processors_mut());
                        });
                        Some((store.project().clone(), store.path().map(PathBuf::from)))
                    })
                }) else {
                    break;
                };
                if let Some((project, source)) = snapshot {
                    let directory = directory.clone();
                    let result = executor
                        .spawn(async move {
                            crate::autosave::write_backup(&directory, &project, source.as_deref())
                        })
                        .await;
                    if let Err(error) = result {
                        tracing::warn!(%error, "autosave failed");
                    }
                }
            }
        })
        .detach();
    }

    pub(super) fn offer_recovery(
        &mut self,
        backup: PathBuf,
        launch_project: Option<PathBuf>,
        play: bool,
        mode: Option<PlayMode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let workspace = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let skip_workspace = workspace.clone();
            let launch_project = launch_project.clone();
            let recover_workspace = workspace.clone();
            let backup = backup.clone();
            dialog
                .title(RECOVERY_TITLE)
                .child(RECOVERY_BODY)
                .close_button(false)
                .overlay_closable(false)
                .keyboard(false)
                .footer(
                    DialogFooter::new()
                        .child(Button::new("recovery-skip").label(RECOVERY_SKIP).on_click(
                            move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = skip_workspace.update(cx, |this, cx| {
                                    if let Some(path) = &launch_project {
                                        this.open_then(path.clone(), play, mode, window, cx);
                                    } else {
                                        this.start_playing(play, mode, cx);
                                    }
                                });
                            },
                        ))
                        .child(
                            Button::new("recovery-open")
                                .label(RECOVERY_OPEN)
                                .primary()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = recover_workspace.update(cx, |this, cx| {
                                        this.open_project_copy(backup.clone(), window, cx);
                                    });
                                }),
                        ),
                )
        });
    }
}
