//! Collects bindings from every UI crate and adds the global ones.

use gpui::KeyBinding;
use studio_state::SettingsTab;
use studio_state::actions::*;

use super::config::*;
use crate::menus::OpenCommandPalette;

gpui::actions!(openstudio, [Quit]);

/// Bindings that carry the primary modifier.
fn command_bindings() -> Vec<KeyBinding> {
    let context = Some(WORKSPACE);
    vec![
        KeyBinding::new(PLAY_PAUSE, PlayPause, context),
        KeyBinding::new(
            studio_ui::primary_shortcut!("p"),
            ToggleCountIn,
            Some(WORKSPACE_NOT_INPUT),
        ),
        KeyBinding::new(METRONOME, ToggleMetronome, context),
        KeyBinding::new(PANIC, Panic, context),
        KeyBinding::new(TYPING_PIANO, ToggleTypingPiano, context),
        KeyBinding::new(UNDO, Undo, context),
        KeyBinding::new(UNDO_STEP, UndoStep, context),
        KeyBinding::new(REDO, Redo, context),
        KeyBinding::new(OPEN, Open, context),
        KeyBinding::new(SAVE, Save, context),
        KeyBinding::new(SAVE_AS, SaveAs, context),
        KeyBinding::new(SAVE_NEW_VERSION, SaveNewVersion, context),
        KeyBinding::new(EXPORT, ExportWav, context),
        KeyBinding::new(NEXT_EMPTY_PATTERN, NextEmptyPattern, context),
        KeyBinding::new(CLONE_PATTERN, ClonePattern, context),
        KeyBinding::new(COMMAND_PALETTE, OpenCommandPalette, context),
        KeyBinding::new(QUIT, Quit, None),
    ]
}

/// Bindings without the primary modifier, which a text input must win.
fn plain_bindings() -> Vec<KeyBinding> {
    let context = Some(WORKSPACE_NOT_INPUT);
    let mut bindings = vec![
        KeyBinding::new(TOGGLE_PLAY, TogglePlay, context),
        KeyBinding::new("r", ToggleRecord, context),
        KeyBinding::new(
            MIDI_SETTINGS,
            OpenSettings {
                tab: SettingsTab::Midi,
            },
            context,
        ),
        KeyBinding::new(
            PROJECT_INFO,
            OpenSettings {
                tab: SettingsTab::Info,
            },
            context,
        ),
        KeyBinding::new(SONG_MODE, ToggleSongMode, context),
        KeyBinding::new(TOGGLE_SNAP, ToggleSnap, context),
        KeyBinding::new(NEXT_PATTERN, NextPattern, context),
        KeyBinding::new(PREV_PATTERN, PrevPattern, context),
        KeyBinding::new(RENAME_PATTERN, RenamePattern, context),
        KeyBinding::new(PLAYLIST, TogglePlaylist, context),
        KeyBinding::new(CHANNEL_RACK, ToggleChannelRack, context),
        KeyBinding::new(PIANO_ROLL, TogglePianoRoll, context),
        KeyBinding::new(MIXER, ToggleMixer, context),
        KeyBinding::new(BROWSER, ToggleBrowser, context),
        KeyBinding::new(MAXIMIZE, MaximizePlaylist, context),
        KeyBinding::new(CLOSE_PANEL, CloseFocusedPanel, context),
        KeyBinding::new(CLOSE_ALL, CloseAllPanels, context),
        KeyBinding::new(CYCLE, CyclePanels, context),
        KeyBinding::new(HELP, OpenHelp, context),
    ];
    bindings.extend(
        HELP_KEYS
            .iter()
            .map(|key| KeyBinding::new(key, OpenHelp, context)),
    );
    bindings.extend(
        OPEN_RECENT
            .iter()
            .enumerate()
            .map(|(index, key)| KeyBinding::new(key, OpenRecent { index }, context)),
    );
    bindings
}

/// Every binding of the app. Panel bindings come after the global ones, so a
/// focused panel wins where both use a key.
pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    [
        command_bindings(),
        plain_bindings(),
        studio_ui::key_bindings(),
        studio_editors::key_bindings(),
        studio_panels::key_bindings(),
    ]
    .concat()
}
