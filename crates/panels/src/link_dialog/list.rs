//! Every controller link of the project and the settings, to edit or
//! remove.

use gpui::component::Sizable as _;
use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};
use studio_core::ControllerLink;
use studio_state::{AppState, remove_controller_link};
use studio_ui::theme;

use super::config::*;
use super::{open_edit, source_name, target_name};

/// Opens the list of controller links.
pub fn open_links(window: &mut Window, cx: &mut App) {
    let view = cx.new(LinkList::new);
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(LIST_TITLE)
            .w(px(LIST_WIDTH))
            .child(view.clone())
    });
}

struct LinkList {
    _subscriptions: [Subscription; 2],
}

impl LinkList {
    fn new(cx: &mut Context<Self>) -> Self {
        let app = AppState::global(cx);
        let (project, workspace) = (app.project.clone(), app.workspace.clone());
        Self {
            _subscriptions: [
                cx.observe(&project, |_, _, cx| cx.notify()),
                cx.observe(&workspace, |_, _, cx| cx.notify()),
            ],
        }
    }
}

fn link_row(index: usize, link: ControllerLink, global: bool, cx: &App) -> impl IntoElement {
    let muted = theme(cx).colors.text_muted;
    let edit = Button::new(("link-edit", index))
        .xsmall()
        .label(EDIT)
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            open_edit(link, global, window, cx);
        });
    let remove = Button::new(("link-remove", index))
        .xsmall()
        .label(REMOVE)
        .on_click(move |_, _, cx| {
            if let Err(error) = remove_controller_link(link, global, cx) {
                tracing::warn!(%error, "could not remove controller link");
            }
        });
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(
            div()
                .w(px(SOURCE_WIDTH))
                .text_xs()
                .child(source_name(&link)),
        )
        .child(div().flex_1().text_xs().child(target_name(link.target, cx)))
        .child(div().text_xs().text_color(muted).child(if global {
            GLOBAL_SCOPE
        } else {
            PROJECT_SCOPE
        }))
        .child(edit)
        .child(remove)
}

impl Render for LinkList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = AppState::global(cx);
        let own = app.project.read(cx).project().controller_links.clone();
        let global = app.workspace.read(cx).global_links.clone();
        let rows: Vec<_> = own
            .iter()
            .map(|link| (*link, false))
            .chain(global.iter().map(|link| (*link, true)))
            .enumerate()
            .map(|(index, (link, global))| link_row(index, link, global, cx).into_any_element())
            .collect();
        let body = div().flex().flex_col().gap(px(GAP));
        if rows.is_empty() {
            return body.child(div().text_xs().child(NO_LINKS));
        }
        body.children(rows)
    }
}
