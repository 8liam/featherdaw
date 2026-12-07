//! Actions and key bindings.

use gpui::{Action, KeyBinding};

gpui::actions!(channel_rack, [FocusPlaylist]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Action)]
#[action(namespace = channel_rack, no_json)]
pub(super) enum RackCommand {
    Mute(usize),
    Solo(usize),
    Select(isize),
    Move(isize),
    Clone,
    Delete,
    Route,
    Copy,
    Cut,
    Paste,
    Shift(i64),
}

/// Bindings in the `ChannelRack` context.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = Some("ChannelRack && !Input");
    let mut keys = vec![
        KeyBinding::new("up", RackCommand::Select(-1), context),
        KeyBinding::new("down", RackCommand::Select(1), context),
        KeyBinding::new("alt-up", RackCommand::Move(-1), context),
        KeyBinding::new("alt-down", RackCommand::Move(1), context),
        KeyBinding::new("alt-c", RackCommand::Clone, context),
        KeyBinding::new("alt-delete", RackCommand::Delete, context),
        KeyBinding::new("cmd-l", RackCommand::Route, context),
        KeyBinding::new("cmd-c", RackCommand::Copy, context),
        KeyBinding::new("cmd-x", RackCommand::Cut, context),
        KeyBinding::new("cmd-v", RackCommand::Paste, context),
        KeyBinding::new("cmd-shift-left", RackCommand::Shift(-1), context),
        KeyBinding::new("cmd-shift-right", RackCommand::Shift(1), context),
        KeyBinding::new("cmd-enter", FocusPlaylist, context),
    ];
    let digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    let solo_digits = [
        "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-8", "cmd-9", "cmd-0",
    ];
    for (index, (mute, solo)) in digits.into_iter().zip(solo_digits).enumerate() {
        keys.push(KeyBinding::new(mute, RackCommand::Mute(index), context));
        keys.push(KeyBinding::new(solo, RackCommand::Solo(index), context));
    }
    keys
}
