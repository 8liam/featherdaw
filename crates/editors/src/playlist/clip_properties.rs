//! F2 on a selected clip opens its properties: FL Studio's clip menu
//! "Rename and recolor". With nothing selected the key falls through to the
//! app's pattern rename.

use gpui::{Context, Div, InteractiveElement as _, KeyBinding};

use super::config::{CLIP_PROPERTIES_KEY, KEY_CONTEXT};
use crate::shared::types::Editor;

gpui::actions!(Playlist, [ClipProperties]);

/// The binding, in the playlist's focus context outside text inputs.
pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    vec![KeyBinding::new(
        CLIP_PROPERTIES_KEY,
        ClipProperties,
        Some(&format!("{KEY_CONTEXT} && !Input")),
    )]
}

pub(crate) fn listen(element: Div, cx: &mut Context<Editor>) -> Div {
    element.on_action(cx.listener(|editor, _: &ClipProperties, window, cx| {
        if !editor.open_selected_properties(window, cx) {
            cx.propagate();
        }
    }))
}
