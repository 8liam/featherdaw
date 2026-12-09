//! Right-click menus on knobs and faders.

use std::{cell::Cell, rc::Rc};

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{AnyElement, DismissEvent, Div, IntoElement as _, Stateful};

use super::ContextAction;

/// `element` with a right-click menu of `actions`, or unchanged when there are none.
pub(crate) fn with_context_menu(
    element: Stateful<Div>,
    actions: Vec<ContextAction>,
    menu_open: Option<Rc<Cell<bool>>>,
) -> AnyElement {
    if actions.is_empty() {
        return element.into_any_element();
    }
    element
        .context_menu(move |menu, window, cx| {
            if let Some(open) = &menu_open {
                open.set(true);
                let dismissed = open.clone();
                window
                    .subscribe(&cx.entity(), cx, move |_, _: &DismissEvent, window, _| {
                        dismissed.set(false);
                        window.refresh();
                    })
                    .detach();
                let released = open.clone();
                cx.on_release(move |_, _| released.set(false)).detach();
                window.refresh();
            }
            actions.iter().fold(menu, |menu, action| {
                let handler = action.handler.clone();
                menu.item(
                    PopupMenuItem::new(action.label.clone())
                        .on_click(move |_, window, cx| handler(window, cx)),
                )
            })
        })
        .into_any_element()
}
