//! Actions and bindings in the mixer context.

use gpui::KeyBinding;

use super::config::BINDING_CONTEXT;

gpui::actions!(
    mixer,
    [
        SoloTrack,
        RenameTrack,
        LinkChannels,
        MoveTrackLeft,
        MoveTrackRight,
        SelectAllTracks
    ]
);

/// Bindings in the `Mixer` context.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = Some(BINDING_CONTEXT);
    vec![
        KeyBinding::new("s", SoloTrack, context),
        KeyBinding::new("f2", RenameTrack, context),
        KeyBinding::new("cmd-l", LinkChannels, context),
        KeyBinding::new("alt-left", MoveTrackLeft, context),
        KeyBinding::new("alt-right", MoveTrackRight, context),
        KeyBinding::new("cmd-a", SelectAllTracks, context),
    ]
}
