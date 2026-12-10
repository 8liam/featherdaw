//! The macOS menu bar.

use std::path::{Path, PathBuf};

use gpui::{Action, App, Menu, MenuItem};
use studio_state::actions;
use studio_ui::bindings::{BROWSER_KEY_LABEL, shortcut_label};

use super::config::*;
use super::types::*;
use crate::keymap::Quit;
use crate::utils::recent_entries;

impl FromMenu {
    /// The action the menu item stands for.
    pub(crate) fn action(&self) -> Box<dyn Action> {
        match self.0 {
            MenuCommand::PlayStop => Box::new(actions::TogglePlay),
            MenuCommand::SongMode => Box::new(actions::ToggleSongMode),
            MenuCommand::NextPattern => Box::new(actions::NextPattern),
            MenuCommand::PrevPattern => Box::new(actions::PrevPattern),
            MenuCommand::RenamePattern => Box::new(actions::RenamePattern),
            MenuCommand::Snap => Box::new(actions::ToggleSnap),
            MenuCommand::Playlist => Box::new(actions::TogglePlaylist),
            MenuCommand::ChannelRack => Box::new(actions::ToggleChannelRack),
            MenuCommand::PianoRoll => Box::new(actions::TogglePianoRoll),
            MenuCommand::Mixer => Box::new(actions::ToggleMixer),
            MenuCommand::Browser => Box::new(actions::ToggleBrowser),
            MenuCommand::Maximize => Box::new(actions::MaximizePlaylist),
            MenuCommand::CloseAll => Box::new(actions::CloseAllPanels),
            MenuCommand::Help => Box::new(actions::OpenHelp),
            MenuCommand::Demo => Box::new(actions::OpenDemo),
            MenuCommand::Recent(index) => Box::new(actions::OpenRecent { index }),
        }
    }
}

fn menu(name: &'static str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.into(),
        items,
        disabled: false,
    }
}

fn plain(name: &'static str, command: MenuCommand) -> MenuItem {
    MenuItem::action(shortcut_label(name), FromMenu(command))
}

fn file_menu(recent: &[PathBuf]) -> Menu {
    let mut recent: Vec<MenuItem> = recent_entries(recent, Path::exists)
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            MenuItem::action(entry.name, FromMenu(MenuCommand::Recent(index)))
                .disabled(!entry.available)
        })
        .collect();
    let empty = recent.is_empty();
    recent.extend([
        MenuItem::separator(),
        MenuItem::action(CLEAR_RECENT, ClearRecent).disabled(empty),
    ]);
    menu(
        FILE,
        vec![
            MenuItem::action(OPEN, actions::Open),
            MenuItem::submenu(menu(OPEN_RECENT, recent)),
            MenuItem::separator(),
            MenuItem::action(SAVE, actions::Save),
            MenuItem::action(SAVE_AS, actions::SaveAs),
            MenuItem::action(SAVE_NEW_VERSION, actions::SaveNewVersion),
            MenuItem::separator(),
            MenuItem::action(EXPORT_16, actions::ExportWav),
            MenuItem::action(EXPORT_24, ExportWav24),
        ],
    )
}

fn view_menu() -> Menu {
    menu(
        VIEW,
        vec![
            plain(PLAYLIST, MenuCommand::Playlist),
            plain(CHANNEL_RACK, MenuCommand::ChannelRack),
            plain(PIANO_ROLL, MenuCommand::PianoRoll),
            plain(MIXER, MenuCommand::Mixer),
            MenuItem::action(
                format!("{BROWSER}  ({BROWSER_KEY_LABEL})"),
                FromMenu(MenuCommand::Browser),
            ),
            MenuItem::separator(),
            plain(MAXIMIZE, MenuCommand::Maximize),
            plain(CLOSE_ALL, MenuCommand::CloseAll),
            MenuItem::separator(),
            MenuItem::action(DEBUG_OVERLAY, ToggleDebugOverlay),
        ],
    )
}

fn options_menu() -> Menu {
    menu(
        OPTIONS,
        vec![
            plain(PLAY_STOP, MenuCommand::PlayStop),
            plain(SONG_MODE, MenuCommand::SongMode),
            MenuItem::action(METRONOME, actions::ToggleMetronome),
            MenuItem::action(TYPING_PIANO, actions::ToggleTypingPiano),
            plain(TOGGLE_SNAP, MenuCommand::Snap),
            MenuItem::separator(),
            MenuItem::action(PANIC, actions::Panic),
            MenuItem::action(
                "Audio and MIDI settings",
                studio_state::actions::AudioMidiSettings,
            ),
            MenuItem::action(RESTART_AUDIO, RestartAudio),
            MenuItem::separator(),
            MenuItem::action(PLUGINS, ShowPlugins),
        ],
    )
}

/// Registers the menu bar. Call again when the recent files change.
pub(crate) fn install(recent: &[PathBuf], cx: &mut App) {
    cx.set_menus(bar(recent));
}

/// The menu bar. The command palette and the shortcuts sheet read it too.
pub(crate) fn bar(recent: &[PathBuf]) -> Vec<Menu> {
    vec![
        menu(
            APP_MENU,
            vec![
                MenuItem::action(HIDE, Hide),
                MenuItem::separator(),
                MenuItem::action(QUIT, Quit),
            ],
        ),
        file_menu(recent),
        menu(
            EDIT,
            vec![
                MenuItem::action(UNDO, actions::Undo),
                MenuItem::action(UNDO_STEP, actions::UndoStep),
                MenuItem::action(REDO, actions::Redo),
            ],
        ),
        menu(
            ADD,
            vec![
                MenuItem::action(ADD_CHANNEL, AddChannel),
                MenuItem::action(ADD_TRACK, AddPlaylistTrack),
                MenuItem::action(shortcut_label(ADD_PATTERN), actions::NextEmptyPattern),
            ],
        ),
        menu(
            PATTERNS,
            vec![
                plain(NEXT_PATTERN, MenuCommand::NextPattern),
                plain(PREV_PATTERN, MenuCommand::PrevPattern),
                MenuItem::action(CLONE_PATTERN, actions::ClonePattern),
                plain(RENAME_PATTERN, MenuCommand::RenamePattern),
            ],
        ),
        view_menu(),
        options_menu(),
        menu(WINDOW, vec![MenuItem::action(MINIMIZE, Minimize)]),
        menu(
            HELP,
            vec![
                MenuItem::action(COMMAND_PALETTE, OpenCommandPalette),
                plain(SHORTCUTS, MenuCommand::Help),
                plain(OPEN_DEMO, MenuCommand::Demo),
            ],
        ),
    ]
}
