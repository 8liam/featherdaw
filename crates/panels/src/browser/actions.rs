//! Actions and key bindings.

use gpui::KeyBinding;

gpui::actions!(
    browser,
    [
        FocusSearch,
        PreviousSample,
        NextSample,
        ReplaceSample,
        CollapseAll,
        NextMatch
    ]
);

/// Bindings in the `Browser` context.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = Some(super::config::KEY_CONTEXT);
    let tree = Some("Browser && !Input");
    vec![
        KeyBinding::new("cmd-f", FocusSearch, context),
        KeyBinding::new("shift-up", PreviousSample, tree),
        KeyBinding::new("shift-down", NextSample, tree),
        KeyBinding::new("enter", ReplaceSample, tree),
        KeyBinding::new("cmd-up", CollapseAll, tree),
        KeyBinding::new("f3", NextMatch, tree),
    ]
}
