//! Actions and key bindings.

use gpui::KeyBinding;

gpui::actions!(
    browser,
    [
        FocusSearch,
        PreviousSample,
        NextSample,
        SelectPrevious,
        SelectNext,
        CollapseFolder,
        ExpandFolder,
        Activate,
        CollapseAll,
        NextMatch,
        Back,
        Forward
    ]
);

/// Bindings in the `Browser` context.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = Some(super::config::KEY_CONTEXT);
    let tree = Some("Browser && !Input");
    vec![
        KeyBinding::new(studio_ui::primary_shortcut!("f"), FocusSearch, context),
        KeyBinding::new("shift-up", PreviousSample, tree),
        KeyBinding::new("shift-down", NextSample, tree),
        KeyBinding::new("up", SelectPrevious, tree),
        KeyBinding::new("down", SelectNext, tree),
        KeyBinding::new("left", CollapseFolder, tree),
        KeyBinding::new("right", ExpandFolder, tree),
        KeyBinding::new("enter", Activate, tree),
        KeyBinding::new(studio_ui::primary_shortcut!("up"), CollapseAll, tree),
        KeyBinding::new("f3", NextMatch, tree),
        KeyBinding::new("backspace", Back, tree),
        KeyBinding::new("shift-backspace", Forward, tree),
    ]
}
