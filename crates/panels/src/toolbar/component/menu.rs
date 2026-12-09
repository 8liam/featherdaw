//! Compact toolbar access to the workspace actions.

use gpui::IntoElement;
use gpui::component::{IconName, Sizable as _, button::Button, menu::DropdownMenu as _};
use studio_state::actions::*;

pub(super) fn main_menu() -> impl IntoElement {
    Button::new("studio-menu")
        .small()
        .icon(IconName::Menu)
        .tooltip("Open menu")
        .dropdown_menu(|menu, window, cx| {
            menu.submenu("File", window, cx, |menu, _, _| {
                menu.menu("Open…", Box::new(Open))
                    .menu("Save", Box::new(Save))
                    .menu("Save as…", Box::new(SaveAs))
                    .menu("Save new version", Box::new(SaveNewVersion))
                    .separator()
                    .menu("Export WAV…", Box::new(ExportWav))
                    .menu("Export WAV (24-bit)…", Box::new(ExportWav24))
            })
            .submenu("Edit", window, cx, |menu, _, _| {
                menu.menu("Undo / redo", Box::new(Undo))
                    .menu("Step back", Box::new(UndoStep))
                    .menu("Redo", Box::new(Redo))
            })
            .submenu("Add", window, cx, |menu, _, _| {
                menu.menu("Channel", Box::new(AddChannel))
                    .menu("Playlist track", Box::new(AddPlaylistTrack))
                    .menu("Empty pattern", Box::new(NextEmptyPattern))
            })
            .submenu("Patterns", window, cx, |menu, _, _| {
                menu.menu("Next pattern", Box::new(NextPattern))
                    .menu("Previous pattern", Box::new(PrevPattern))
                    .menu("Clone pattern", Box::new(ClonePattern))
                    .menu("Rename pattern…", Box::new(RenamePattern))
            })
            .submenu("View", window, cx, |menu, _, _| {
                menu.menu("Playlist", Box::new(TogglePlaylist))
                    .menu("Piano roll", Box::new(TogglePianoRoll))
                    .menu("Channel rack", Box::new(ToggleChannelRack))
                    .menu("Mixer", Box::new(ToggleMixer))
                    .menu("Browser", Box::new(ToggleBrowser))
                    .separator()
                    .menu("Close all panels", Box::new(CloseAllPanels))
            })
            .submenu("Options", window, cx, |menu, _, _| {
                menu.menu("Metronome", Box::new(ToggleMetronome))
                    .menu("Typing keyboard to piano", Box::new(ToggleTypingPiano))
                    .menu("Toggle snap", Box::new(ToggleSnap))
                    .separator()
                    .menu("Audio and MIDI settings", Box::new(AudioMidiSettings))
                    .menu("Restart audio", Box::new(RestartAudio))
            })
            .submenu("Help", window, cx, |menu, _, _| {
                menu.menu("Keyboard shortcuts", Box::new(OpenHelp))
            })
        })
}
