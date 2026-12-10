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
use crate::toolbar::config::{
    LEFT_PANEL_WIDTH, MENU_ADD, MENU_EDIT, MENU_FILE, MENU_HELP, MENU_OPTIONS, MENU_PATTERNS,
    MENU_TOOLS, MENU_VIEW, RECESS_CORNER, ROW_HEIGHT, UNAVAILABLE_OPACITY,
};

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
    menu.menu("Open…", Box::new(Open))
        .menu("Save", Box::new(Save))
        .menu("Save as…", Box::new(SaveAs))
        .menu("Save new version", Box::new(SaveNewVersion))
        .separator()
        .menu("Export WAV…", Box::new(ExportWav))
        .menu("Export WAV (24-bit)…", Box::new(ExportWav24))
}

fn edit(menu: PopupMenu) -> PopupMenu {
    menu.menu("Undo / redo", Box::new(Undo))
        .menu("Step back", Box::new(UndoStep))
        .menu("Redo", Box::new(Redo))
}

fn add(menu: PopupMenu) -> PopupMenu {
    menu.menu("Channel", Box::new(AddChannel))
        .menu("Playlist track", Box::new(AddPlaylistTrack))
        .menu("Empty pattern", Box::new(NextEmptyPattern))
}

fn patterns(menu: PopupMenu) -> PopupMenu {
    menu.menu("Next pattern", Box::new(NextPattern))
        .menu("Previous pattern", Box::new(PrevPattern))
        .menu("Clone pattern", Box::new(ClonePattern))
        .menu("Rename pattern…", Box::new(RenamePattern))
}

fn view(menu: PopupMenu) -> PopupMenu {
    menu.menu("Playlist", Box::new(TogglePlaylist))
        .menu("Channel rack", Box::new(ToggleChannelRack))
        .menu("Piano roll", Box::new(TogglePianoRoll))
        .menu("Browser", Box::new(ToggleBrowser))
        .menu("Mixer", Box::new(ToggleMixer))
        .separator()
        .menu("Close all panels", Box::new(CloseAllPanels))
}

fn options(menu: PopupMenu) -> PopupMenu {
    menu.menu("Metronome", Box::new(ToggleMetronome))
        .menu("Typing keyboard to piano", Box::new(ToggleTypingPiano))
        .menu("Toggle snap", Box::new(ToggleSnap))
        .separator()
        .menu("Audio and MIDI settings", Box::new(AudioMidiSettings))
        .menu("Restart audio", Box::new(RestartAudio))
}

fn help(menu: PopupMenu) -> PopupMenu {
    menu.menu("Keyboard shortcuts", Box::new(OpenHelp))
}

/// The recessed panel with the menu words.
pub(crate) fn menu_bar(cx: &App) -> impl IntoElement {
    let colors = theme(cx).colors;
    div()
        .w(px(LEFT_PANEL_WIDTH))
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
