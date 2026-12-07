//! Menu installation. Integration adds File, Edit and the rest.

use gpui::{App, Menu, MenuItem};

use super::config::{APP_MENU, QUIT};
use crate::keymap::Quit;

/// Registers the quit handler and the application menu.
pub(crate) fn install(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.set_menus([Menu {
        name: APP_MENU.into(),
        items: vec![MenuItem::action(QUIT, Quit)],
        disabled: false,
    }]);
}
