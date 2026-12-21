//! Opening FL Studio projects: File > Open, the browser and drag and drop
//! read a .flp into a new, untitled project.

use std::path::PathBuf;

use gpui::component::WindowExt as _;
use gpui::component::notification::Notification;
use gpui::{Context, Window};
use studio_project::{ProjectError, import_flp, resolve_missing_samples};
use studio_state::AppState;

use super::config::{FLP_IMPORT_FAILED, FLP_IMPORTED, FLP_WARNINGS_MORE, FLP_WARNINGS_SHOWN};
use super::files::notify_error;
use super::types::Workspace;
use crate::project_files::open_untitled;

impl Workspace {
    /// Reads an FL Studio project and opens it untitled. Unsaved changes
    /// have been dealt with. Samples not beside the .flp are looked for in
    /// the library folders; what did not carry over is shown after.
    pub(super) fn import_flp(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let roots: Vec<PathBuf> = AppState::global(cx)
            .library
            .read(cx)
            .folders()
            .iter()
            .map(|folder| folder.path.clone())
            .collect();
        let task = cx.background_executor().spawn(async move {
            let mut imported = import_flp(&path)?;
            if !imported.missing_samples.is_empty() && !roots.is_empty() {
                imported.missing_samples = resolve_missing_samples(&mut imported.project, &roots);
            }
            Ok::<_, ProjectError>(imported)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(imported) => {
                    open_untitled(imported.project, cx);
                    this.update_title(window, cx);
                    window.push_notification(warnings(&imported.warnings), cx);
                }
                Err(error) => notify_error(format!("{FLP_IMPORT_FAILED}: {error}"), window, cx),
            });
        })
        .detach();
    }
}

/// The import note: success, or the first few things that did not carry over.
fn warnings(lines: &[String]) -> Notification {
    if lines.is_empty() {
        return Notification::success(FLP_IMPORTED);
    }
    let mut text = format!("{FLP_IMPORTED}:");
    for line in lines.iter().take(FLP_WARNINGS_SHOWN) {
        text.push_str("\n• ");
        text.push_str(line);
    }
    if lines.len() > FLP_WARNINGS_SHOWN {
        text.push_str(&format!(
            "\n{} {FLP_WARNINGS_MORE}",
            lines.len() - FLP_WARNINGS_SHOWN
        ));
    }
    Notification::warning(text)
}
