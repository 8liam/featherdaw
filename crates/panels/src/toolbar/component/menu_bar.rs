//! FL-style text menu: one word per top-level menu, each opening its dropdown.
//!
//! The menu bodies mirror `menu.rs` until the shared menu definition lands.
//! Then `MENUS` reads from that definition and the rest stays as is.

use gpui::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenu},
    tooltip::Tooltip,
};
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, div, px,
};
use studio_state::actions::*;
use studio_ui::theme;

use crate::toolbar::buttons::unavailable_hint;
use crate::toolbar::config::*;

/// Fills a dropdown.
type MenuBody = fn(PopupMenu) -> PopupMenu;

/// Top-level menus in FL order. `None` marks a menu openstudio lacks.
const MENUS: [(&str, Option<MenuBody>); 8] = [
    (MENU_FILE, Some(file)),
    (MENU_EDIT, Some(edit)),
    (MENU_ADD, Some(add)),
    (MENU_PATTERNS, Some(patterns)),
    (MENU_VIEW, Some(view)),
    (MENU_OPTIONS, Some(options)),
    (MENU_TOOLS, None),
    (MENU_HELP, Some(help)),
];

fn file(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_OPEN, Box::new(Open))
        .menu(ITEM_SAVE, Box::new(Save))
        .menu(ITEM_SAVE_AS, Box::new(SaveAs))
        .menu(ITEM_SAVE_NEW_VERSION, Box::new(SaveNewVersion))
        .separator()
        .menu(ITEM_EXPORT_WAV, Box::new(ExportWav))
        .menu(ITEM_EXPORT_WAV24, Box::new(ExportWav24))
}

fn edit(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_UNDO, Box::new(Undo))
        .menu(ITEM_UNDO_STEP, Box::new(UndoStep))
        .menu(ITEM_REDO, Box::new(Redo))
}

fn add(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_ADD_CHANNEL, Box::new(AddChannel))
        .menu(ITEM_ADD_PLAYLIST_TRACK, Box::new(AddPlaylistTrack))
        .menu(ITEM_NEXT_EMPTY_PATTERN, Box::new(NextEmptyPattern))
}

fn patterns(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_NEXT_PATTERN, Box::new(NextPattern))
        .menu(ITEM_PREV_PATTERN, Box::new(PrevPattern))
        .menu(ITEM_CLONE_PATTERN, Box::new(ClonePattern))
        .menu(ITEM_RENAME_PATTERN, Box::new(RenamePattern))
}

fn view(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_TOGGLE_PLAYLIST, Box::new(TogglePlaylist))
        .menu(ITEM_TOGGLE_CHANNEL_RACK, Box::new(ToggleChannelRack))
        .menu(ITEM_TOGGLE_PIANO_ROLL, Box::new(TogglePianoRoll))
        .menu(ITEM_TOGGLE_BROWSER, Box::new(ToggleBrowser))
        .menu(ITEM_TOGGLE_MIXER, Box::new(ToggleMixer))
        .separator()
        .menu(ITEM_CLOSE_ALL_PANELS, Box::new(CloseAllPanels))
}

fn options(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_TOGGLE_METRONOME, Box::new(ToggleMetronome))
        .menu(ITEM_TOGGLE_TYPING_PIANO, Box::new(ToggleTypingPiano))
        .menu(ITEM_TOGGLE_SNAP, Box::new(ToggleSnap))
        .separator()
        .menu(ITEM_AUDIO_MIDI_SETTINGS, Box::new(AudioMidiSettings))
        .menu(ITEM_RESTART_AUDIO, Box::new(RestartAudio))
}

fn help(menu: PopupMenu) -> PopupMenu {
    menu.menu(ITEM_OPEN_HELP, Box::new(OpenHelp))
}

/// The recessed panel with the menu words.
pub(crate) fn menu_bar(cx: &App) -> impl IntoElement {
    let colors = theme(cx).colors;
    div()
        .min_w(px(LEFT_PANEL_WIDTH))
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .rounded(px(RECESS_CORNER))
        .bg(colors.panel)
        .children(MENUS.into_iter().map(|(word, body)| {
            match body {
                Some(body) => Button::new(word)
                    .xsmall()
                    .ghost()
                    .label(word)
                    .dropdown_menu(move |menu, _, _| body(menu))
                    .into_any_element(),
                None => div()
                    .id(word)
                    .px_1()
                    .text_xs()
                    .opacity(UNAVAILABLE_OPACITY)
                    .child(word)
                    .tooltip(move |window, cx| {
                        Tooltip::new(unavailable_hint(word)).build(window, cx)
                    })
                    .into_any_element(),
            }
        }))
}
