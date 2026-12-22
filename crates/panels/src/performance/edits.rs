//! Project edits of the launch grid.

use gpui::App;
use studio_core::{ClipSource, Edit, LaunchContent, LaunchQuantize, LaunchSlot, PlaylistTrackId};
use studio_state::AppState;

/// Applies `edit` and shows why when the project refuses it.
fn apply(edit: Edit, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        hint(error.to_string(), cx);
    }
}

pub(super) fn hint(text: impl Into<gpui::SharedString>, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(text, cx));
}

/// The slot at a cell of the open project.
pub(super) fn slot_at(track: PlaylistTrackId, scene: u8, cx: &App) -> Option<LaunchSlot> {
    let project = AppState::global(cx).project.read(cx).project();
    project.performance.slot(track, scene).copied()
}

/// Fills a cell. A filled one keeps its mode and MIDI key.
pub(super) fn fill(track: PlaylistTrackId, scene: u8, content: LaunchContent, cx: &mut App) {
    let current = slot_at(track, scene, cx);
    set_slot(
        LaunchSlot {
            track,
            scene,
            content,
            mode: current.map(|slot| slot.mode).unwrap_or_default(),
            key: current.and_then(|slot| slot.key),
        },
        cx,
    );
}

/// Content that loops all of `source`.
pub(super) fn whole(source: ClipSource) -> LaunchContent {
    LaunchContent::Clip {
        source,
        length: None,
    }
}

pub(super) fn set_slot(slot: LaunchSlot, cx: &mut App) {
    apply(
        Edit::SetLaunchSlot {
            track: slot.track,
            scene: slot.scene,
            slot: Some(slot),
        },
        cx,
    );
}

pub(super) fn clear(track: PlaylistTrackId, scene: u8, cx: &mut App) {
    apply(
        Edit::SetLaunchSlot {
            track,
            scene,
            slot: None,
        },
        cx,
    );
}

pub(super) fn toggle_power(cx: &mut App) {
    let project = AppState::global(cx).project.read(cx).project();
    let (enabled, quantize) = (project.performance.enabled, project.performance.quantize);
    apply(
        Edit::SetPerformance {
            enabled: !enabled,
            quantize,
        },
        cx,
    );
}

pub(super) fn set_quantize(quantize: LaunchQuantize, cx: &mut App) {
    let enabled = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .performance
        .enabled;
    apply(Edit::SetPerformance { enabled, quantize }, cx);
}
