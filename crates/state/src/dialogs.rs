//! Dialogs that live in crates the editors cannot use, opened through a
//! hook the app sets at startup.

use gpui::{App, Global, Window};
use studio_core::LinkTarget;

/// Opens "Link to controller" for a target.
pub type LinkDialog = fn(LinkTarget, &mut Window, &mut App);

struct Dialogs {
    link: LinkDialog,
}

impl Global for Dialogs {}

/// Sets what [`open_link_dialog`] opens.
pub fn set_link_dialog(link: LinkDialog, cx: &mut App) {
    cx.set_global(Dialogs { link });
}

/// Opens "Link to controller" for `target`. False when the app set no
/// dialog, as in tests.
pub fn open_link_dialog(target: LinkTarget, window: &mut Window, cx: &mut App) -> bool {
    let Some(link) = cx.try_global::<Dialogs>().map(|dialogs| dialogs.link) else {
        return false;
    };
    link(target, window, cx);
    true
}
