//! Controller edits from the panels: create, change and unlink.

use std::borrow::Cow;

use gpui::{App, Window};
use studio_core::{
    ChannelId, Controller, ControllerField, ControllerId, ControllerKind, ControllerKindTag, Edit,
    EditLabel, EnvelopeSettings, FormulaSettings, KeyboardSettings, MAX_PEAK_CONTROLLERS,
    MixerTrackIndex, PeakSettings, TargetLink, XySettings,
};
use studio_state::AppState;

use super::config::{ADD_CONTROLLER, EDIT_CONTROLLER};

fn hint(message: impl std::fmt::Display, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message.to_string(), cx));
}

fn apply(label: &'static str, edit: Edit, cx: &mut App) -> bool {
    let project = AppState::global(cx).project.clone();
    let edit = Edit::Batch {
        label: EditLabel(Cow::Borrowed(label)),
        edits: vec![edit],
    };
    match project.update(cx, |store, cx| store.apply(edit, cx)) {
        Ok(()) => true,
        Err(error) => {
            hint(error, cx);
            false
        }
    }
}

/// A controller by id, cloned.
pub(super) fn controller(id: ControllerId, cx: &App) -> Option<Controller> {
    AppState::global(cx)
        .project
        .read(cx)
        .project()
        .controller(id)
        .cloned()
}

/// Changes one field of a controller.
pub(super) fn set(id: ControllerId, field: ControllerField, cx: &mut App) {
    apply(EDIT_CONTROLLER, Edit::SetController { id, field }, cx);
}

/// Changes a controller's kind settings with `change`.
pub(super) fn set_kind(id: ControllerId, change: impl FnOnce(&mut ControllerKind), cx: &mut App) {
    let Some(mut kind) = controller(id, cx).map(|controller| controller.kind) else {
        return;
    };
    change(&mut kind);
    set(id, ControllerField::Kind(kind), cx);
}

/// Changes a controller's links with `change`.
pub(super) fn set_targets(
    id: ControllerId,
    change: impl FnOnce(&mut Vec<TargetLink>),
    cx: &mut App,
) {
    let Some(mut targets) = controller(id, cx).map(|controller| controller.targets) else {
        return;
    };
    change(&mut targets);
    set(id, ControllerField::Targets(targets), cx);
}

/// What a new controller reads.
#[derive(Debug, Clone, Copy)]
pub(super) enum NewController {
    Peak(MixerTrackIndex),
    Formula,
    Xy,
    Envelope(ChannelId),
    Keyboard(ChannelId),
}

/// Adds a controller with default settings and opens its editor.
pub(super) fn create(new: NewController, window: &mut Window, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    let (id, count) = project.update(cx, |store, _| {
        (
            store.allocate_controller_id(),
            store.project().controllers.len(),
        )
    });
    if count >= MAX_PEAK_CONTROLLERS {
        hint(studio_core::EditError::LimitReached, cx);
        return;
    }
    let kind = match new {
        NewController::Peak(source) => ControllerKind::Peak(PeakSettings::new(source)),
        NewController::Formula => ControllerKind::Formula(FormulaSettings::default()),
        NewController::Xy => ControllerKind::Xy(XySettings::default()),
        NewController::Envelope(channel) => {
            ControllerKind::Envelope(EnvelopeSettings::new(channel))
        }
        NewController::Keyboard(channel) => {
            ControllerKind::Keyboard(KeyboardSettings::new(channel))
        }
    };
    let tag: ControllerKindTag = kind.tag();
    let name = format!("{} {}", tag.default_name(), count.saturating_add(1));
    let added = apply(
        ADD_CONTROLLER,
        Edit::AddController {
            controller: Controller::new(id, name, kind),
            index: count,
        },
        cx,
    );
    if added {
        super::editor::open(id, window, cx);
    }
}
