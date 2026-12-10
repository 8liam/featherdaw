//! Channel rack controls for the floating panel title bar.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui::component::{Sizable as _, tooltip::Tooltip};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, px,
};
use studio_ui::{FlGlyph, FlIcon, Lcd, LcdSize, theme};

use super::actions::RackCommand;
use super::config::*;
use super::types::ChannelRack;

/// Menu arrow, display filter and pattern length, shown in the panel title bar.
pub struct ChannelRackHeader {
    rack: WeakEntity<ChannelRack>,
    _subscription: Subscription,
}

impl ChannelRackHeader {
    /// Header controls that follow `rack`.
    pub fn new(rack: &Entity<ChannelRack>, cx: &mut Context<Self>) -> Self {
        Self {
            rack: rack.downgrade(),
            _subscription: cx.observe(rack, |_, _, cx| cx.notify()),
        }
    }
}

impl ChannelRack {
    /// The title bar controls for `rack`, for `FloatingPanel::set_header_controls`.
    pub fn header_controls(rack: &Entity<Self>, cx: &mut App) -> AnyView {
        cx.new(|cx| ChannelRackHeader::new(rack, cx)).into()
    }
}

impl Render for ChannelRackHeader {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme(cx).colors;
        let steps = self
            .rack
            .upgrade()
            .map(|rack| rack.read(cx).steps(cx))
            .unwrap_or_default();
        let drag = self.rack.clone();
        let step = self.rack.clone();
        div()
            .flex()
            .items_center()
            .gap(px(HEADER_GAP))
            .child(options_menu(self.rack.clone(), colors.text))
            .child(
                Button::new("rack-filter")
                    .ghost()
                    .xsmall()
                    .h(px(HEADER_BUTTON_SIZE))
                    .label(FILTER_ALL)
                    .dropdown_caret(true)
                    .tooltip(DISPLAY_FILTER)
                    .dropdown_menu(|menu, _, _| {
                        menu.item(PopupMenuItem::new(FILTER_ALL).checked(true))
                    }),
            )
            .child(
                Lcd::new("pattern-steps", steps.to_string().into())
                    .size(LcdSize::Compact)
                    .min_chars(LENGTH_CHARS)
                    .tooltip(PATTERN_LENGTH)
                    .on_drag(move |delta, _, cx| {
                        let _ = drag.update(cx, |this, cx| this.change_length(delta, cx));
                    })
                    .on_step(move |delta, _, cx| {
                        let _ = step.update(cx, |this, cx| this.change_length(delta, cx));
                    }),
            )
    }
}

/// The menu arrow: channel options built from the rack commands.
fn options_menu(rack: WeakEntity<ChannelRack>, color: gpui::Hsla) -> impl IntoElement {
    let glyph = FlGlyph::new(FlIcon::MenuTriangle)
        .size(px(HEADER_GLYPH_SIZE))
        .color(color);
    Button::new("rack-options")
        .ghost()
        .xsmall()
        .size(px(HEADER_BUTTON_SIZE))
        .child(
            div()
                .id("rack-options-glyph")
                .tooltip(|window, cx| Tooltip::new(CHANNEL_OPTIONS).build(window, cx))
                .child(glyph),
        )
        .dropdown_menu(move |menu, _, _| {
            let sampler = rack.clone();
            let menu = menu
                .item(
                    PopupMenuItem::new(MENU_ADD_SAMPLER).on_click(move |_, _, cx| {
                        let _ = sampler.update(cx, |this, cx| this.add_channel(cx));
                    }),
                )
                .separator();
            let menu = [
                (MENU_CLONE, RackCommand::Clone),
                (MENU_DELETE, RackCommand::Delete),
                (MENU_MOVE_UP, RackCommand::Move(-1)),
                (MENU_MOVE_DOWN, RackCommand::Move(1)),
                (MENU_ROUTE, RackCommand::Route),
            ]
            .into_iter()
            .fold(menu, |menu, item| command_item(menu, &rack, item));
            [
                (MENU_COPY, RackCommand::Copy),
                (MENU_CUT, RackCommand::Cut),
                (MENU_PASTE, RackCommand::Paste),
                (MENU_SHIFT_LEFT, RackCommand::Shift(-1)),
                (MENU_SHIFT_RIGHT, RackCommand::Shift(1)),
            ]
            .into_iter()
            .fold(menu.separator(), |menu, item| {
                command_item(menu, &rack, item)
            })
        })
}

/// Calls the rack directly: a title bar click does not focus the rack, so a
/// dispatched action would miss its key context.
fn command_item(
    menu: PopupMenu,
    rack: &WeakEntity<ChannelRack>,
    (label, command): (&'static str, RackCommand),
) -> PopupMenu {
    let rack = rack.clone();
    menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
        let _ = rack.update(cx, |this, cx| this.command(&command, window, cx));
    }))
}
