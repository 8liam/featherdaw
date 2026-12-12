//! Project file steps shared by the File menu and the control socket:
//! the project as it would be saved, and replacing it with a template.

use gpui::App;
use studio_core::Project;
use studio_state::AppState;

/// The project with panel visibility and plugin state copied in, exactly
/// as a save writes it. No undo step, and the dirty flag is unchanged.
pub(crate) fn synced_project(cx: &mut App) -> Project {
    let app = AppState::global(cx);
    let store = app.project.clone();
    let engine = app.engine.clone();
    let panels = app.workspace.read(cx).panels;
    store.update(cx, |store, cx| {
        store.sync_panel_visibility(|kind| panels.is_visible(kind));
        engine.update(cx, |bridge, _| {
            store.sync_processor_blobs(bridge.processors_mut());
        });
        store.project().clone()
    })
}

/// Swaps in `project` as a new untitled project.
pub(crate) fn open_untitled(project: Project, cx: &mut App) {
    let store = AppState::global(cx).project.clone();
    store.update(cx, |store, cx| store.open_untitled(project, cx));
}
