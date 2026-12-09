//! Right-click menus on knobs and faders.

use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::{AnyElement, Div, IntoElement as _, Stateful};

use super::ContextAction;

/// `element` with a right-click menu of `actions`, or unchanged when there are none.
pub(crate) fn with_context_menu(element: Stateful<Div>, actions: Vec<ContextAction>) -> AnyElement {
    if actions.is_empty() {
        return element.into_any_element();
    }
    element
        .context_menu(move |menu, _, _| {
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
