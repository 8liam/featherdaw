//! Internal controller editor and the menu entries that create and open
//! controllers, in the channel menu and the mixer track menu.

mod config;
mod editor;
mod edits;

use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{Context, Window};
use studio_core::{ChannelId, MixerTrackIndex};
use studio_state::AppState;

use config::*;
use edits::{NewController, create};

/// Adds the controller entries of a channel's menu: an envelope or keyboard
/// controller that follows its notes, and the list of controllers.
pub(crate) fn channel_items(
    menu: PopupMenu,
    channel: ChannelId,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let menu = menu
        .separator()
        .item(
            PopupMenuItem::new(MENU_CREATE_ENVELOPE).on_click(move |_, window, cx| {
                create(NewController::Envelope(channel), window, cx);
            }),
        )
        .item(
            PopupMenuItem::new(MENU_CREATE_KEYBOARD).on_click(move |_, window, cx| {
                create(NewController::Keyboard(channel), window, cx);
            }),
        );
    edit_submenu(menu, window, cx)
}

/// Adds the controller entries of a mixer track's menu: a peak controller
/// that follows it, a formula or X-Y controller, and the list of controllers.
pub(crate) fn mixer_items(
    menu: PopupMenu,
    track: MixerTrackIndex,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let menu = menu
        .separator()
        .item(
            PopupMenuItem::new(MENU_CREATE_PEAK).on_click(move |_, window, cx| {
                create(NewController::Peak(track), window, cx);
            }),
        )
        .item(
            PopupMenuItem::new(MENU_CREATE_FORMULA).on_click(move |_, window, cx| {
                create(NewController::Formula, window, cx);
            }),
        )
        .item(
            PopupMenuItem::new(MENU_CREATE_XY).on_click(move |_, window, cx| {
                create(NewController::Xy, window, cx);
            }),
        );
    edit_submenu(menu, window, cx)
}

/// A submenu that opens the editor of any controller in the project.
fn edit_submenu(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let controllers: Vec<_> = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .controllers
        .iter()
        .map(|controller| (controller.id, controller.name.clone()))
        .collect();
    menu.submenu(MENU_EDIT_CONTROLLERS, window, cx, move |menu, _, _| {
        if controllers.is_empty() {
            return menu.label(MENU_NO_CONTROLLERS);
        }
        controllers.iter().fold(menu, |menu, (id, name)| {
            let id = *id;
            menu.item(
                PopupMenuItem::new(name.clone()).on_click(move |_, window, cx| {
                    editor::open(id, window, cx);
                }),
            )
        })
    })
}
