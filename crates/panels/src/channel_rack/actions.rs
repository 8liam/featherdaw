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
    /// FL's "Fill each N steps" on the selected channels, from step `offset`.
    Fill {
        every: u32,
        offset: u32,
    },
    /// Show or hide the graph editor (FL: Ctrl+K).
    ToggleGraph,
    /// Move the step cursor of the selected channel.
    StepCursor(i32),
    /// Turn the step under the cursor on or off.
    ToggleStep,
    /// Hide the step cursor.
    LeaveSteps,
    /// Play the selected channels' steps back to front.
    Reverse,
    /// Draw new random steps on the selected channels.
    Randomize,
    /// Show the next or previous display filter.
    CycleFilter(isize),
    /// Let the pattern follow its notes in whole bars, or fix its length.
    AutoLength,
}

/// Bindings in the `ChannelRack` context.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = Some("ChannelRack && !Input");
    let mut keys = vec![
        KeyBinding::new("up", RackCommand::Select(-1), context),
        KeyBinding::new("down", RackCommand::Select(1), context),
        KeyBinding::new("alt-up", RackCommand::Move(-1), context),
        KeyBinding::new("alt-down", RackCommand::Move(1), context),
        KeyBinding::new("left", RackCommand::StepCursor(-1), context),
        KeyBinding::new("right", RackCommand::StepCursor(1), context),
        KeyBinding::new("enter", RackCommand::ToggleStep, context),
        KeyBinding::new("escape", RackCommand::LeaveSteps, context),
        KeyBinding::new("pageup", RackCommand::CycleFilter(-1), context),
        KeyBinding::new("pagedown", RackCommand::CycleFilter(1), context),
        KeyBinding::new("alt-c", RackCommand::Clone, context),
        KeyBinding::new("alt-delete", RackCommand::Delete, context),
        KeyBinding::new(
            studio_ui::primary_shortcut!("l"),
            RackCommand::Route,
            context,
        ),
        KeyBinding::new(
            studio_ui::primary_shortcut!("c"),
            RackCommand::Copy,
            context,
        ),
        KeyBinding::new(studio_ui::primary_shortcut!("x"), RackCommand::Cut, context),
        KeyBinding::new(
            studio_ui::primary_shortcut!("v"),
            RackCommand::Paste,
            context,
        ),
        KeyBinding::new(
            studio_ui::primary_shortcut!("shift-left"),
            RackCommand::Shift(-1),
            context,
        ),
        KeyBinding::new(
            studio_ui::primary_shortcut!("shift-right"),
            RackCommand::Shift(1),
            context,
        ),
        KeyBinding::new(
            studio_ui::primary_shortcut!("enter"),
            FocusPlaylist,
            context,
        ),
        KeyBinding::new(
            studio_ui::primary_shortcut!("k"),
            RackCommand::ToggleGraph,
            context,
        ),
    ];
    let digits = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    let solo_digits = [
        studio_ui::primary_shortcut!("1"),
        studio_ui::primary_shortcut!("2"),
        studio_ui::primary_shortcut!("3"),
        studio_ui::primary_shortcut!("4"),
        studio_ui::primary_shortcut!("5"),
        studio_ui::primary_shortcut!("6"),
        studio_ui::primary_shortcut!("7"),
        studio_ui::primary_shortcut!("8"),
        studio_ui::primary_shortcut!("9"),
        studio_ui::primary_shortcut!("0"),
    ];
    for (index, (mute, solo)) in digits.into_iter().zip(solo_digits).enumerate() {
        keys.push(KeyBinding::new(mute, RackCommand::Mute(index), context));
        keys.push(KeyBinding::new(solo, RackCommand::Solo(index), context));
    }
    keys
}
