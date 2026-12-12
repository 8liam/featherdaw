//! File > New from template, Save as template, Open zipped project and
//! Export > Zipped loop package.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::component::WindowExt as _;
use gpui::component::notification::Notification;
use gpui::{Context, PathPromptOptions, Window};
use studio_control::{Response, export_package, unpack_package};
use studio_project::{BuiltinTemplate, load_project, save_project, user_templates_dir};
use studio_state::AppState;

use super::config::*;
use super::files::{dialog_directory, notify_error, suggested_name};
use super::types::Workspace;
use crate::project_files::{open_untitled, synced_project};
use crate::utils::with_extension;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

impl Workspace {
    /// Replaces the project with a built-in template. Unsaved changes have
    /// been dealt with.
    pub(super) fn new_from_template(
        &mut self,
        template: BuiltinTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut project = template.project();
        project.meta.created_unix_secs = now_secs();
        open_untitled(project, cx);
        self.update_title(window, cx);
    }

    /// Asks for a template file and starts an untitled project from it.
    /// Unsaved changes have been dealt with.
    pub(super) fn pick_user_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(TEMPLATE_PROMPT.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let loaded = cx
                .background_executor()
                .spawn(async move { load_project(&path) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match loaded {
                Ok(loaded) => {
                    let mut project = loaded.project;
                    project.meta.created_unix_secs = now_secs();
                    open_untitled(project, cx);
                    this.update_title(window, cx);
                }
                Err(error) => notify_error(format!("{TEMPLATE_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }

    /// Asks for a name in the user templates folder and saves a copy of the
    /// project there. The project keeps its own file.
    pub(super) fn save_as_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = match user_templates_dir() {
            Ok(folder) => folder,
            Err(error) => {
                notify_error(format!("{TEMPLATE_SAVE_FAILED}: {error}"), window, cx);
                return;
            }
        };
        let store = AppState::global(cx).project.read(cx);
        let name = suggested_name(store.path(), &store.project().meta.name, PROJECT_EXTENSION);
        let picked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let path = with_extension(path, PROJECT_EXTENSION);
            let Ok(project) = this.update(cx, |_, cx| synced_project(cx)) else {
                return;
            };
            let target = path.clone();
            let saved = cx
                .background_executor()
                .spawn(async move { save_project(&project, &target) })
                .await;
            let _ = this.update_in(cx, |_, window, cx| match saved {
                Ok(()) => window.push_notification(
                    Notification::success(format!("{TEMPLATE_SAVED}: {}", path.display())),
                    cx,
                ),
                Err(error) => {
                    notify_error(format!("{TEMPLATE_SAVE_FAILED}: {error}"), window, cx);
                }
            });
        })
        .detach();
    }

    /// Asks for a .zip file and writes the project and its files into it.
    pub(super) fn export_package(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let store = AppState::global(cx).project.read(cx);
        let current = store.path().map(Path::to_path_buf);
        let name = suggested_name(
            current.as_deref(),
            &store.project().meta.name,
            PACKAGE_EXTENSION,
        );
        let picked = cx.prompt_for_new_path(&dialog_directory(current.as_deref()), Some(&name));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let path = with_extension(path, PACKAGE_EXTENSION);
            let Ok(project) = this.update(cx, |_, cx| synced_project(cx)) else {
                return;
            };
            let written = cx
                .background_executor()
                .spawn(async move { export_package(&project, path) })
                .await;
            let _ = this.update_in(cx, |_, window, cx| match written {
                Ok(Response::PackageExported {
                    path,
                    files,
                    missing,
                }) => {
                    let text = format!(
                        "{PACKAGE_EXPORTED} {files} {PACKAGE_FILES_SUFFIX}: {}",
                        path.display()
                    );
                    let notification = if missing.is_empty() {
                        Notification::success(text)
                    } else {
                        Notification::warning(format!(
                            "{text}. {PACKAGE_MISSING} {}",
                            missing.len()
                        ))
                    };
                    window.push_notification(notification, cx);
                }
                Ok(_) => {}
                Err(error) => notify_error(format!("{PACKAGE_EXPORT_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }

    /// Asks for a .zip package, unpacks it into a folder named after it and
    /// opens its project. Unsaved changes have been dealt with.
    pub(super) fn pick_package(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(OPEN_PROMPT.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let unpacked = cx
                .background_executor()
                .spawn(async move { unpack_package(&path, None) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| match unpacked {
                Ok(project) => this.open_then(project, false, None, window, cx),
                Err(error) => notify_error(format!("{PACKAGE_OPEN_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }
}
