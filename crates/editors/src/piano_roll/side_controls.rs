//! Buttons beside the piano roll's canvas: the note color over the keyboard
//! and the event lane's target under it.

use std::rc::Rc;

use gpui::component::{Sizable as _, button::ButtonVariants as _, menu::DropdownMenu as _};
use gpui::{App, IntoElement, ParentElement as _, Styled as _, WeakEntity, div, px};
use studio_core::{Note, NoteId, Tick};
use studio_ui::{TooltipExt as _, theme};

use super::config::{
    COLOR_BUTTON_ID, COLOR_SWATCH_HEIGHT, COLOR_SWATCH_WIDTH, COLOR_TOOLTIP, LANE_TARGET_BUTTON_ID,
    LANE_TARGET_HEIGHT, LANE_TARGET_TOOLTIP,
};
use super::menus::{color_items, lane_items};
use super::paint::group_color;
use super::view::PianoView;
use crate::shared::types::Editor;

/// FL's note color selector: a swatch of the group new notes get.
pub(crate) fn color_swatch(
    view: PianoView,
    editor: WeakEntity<Editor>,
    cx: &App,
) -> impl IntoElement {
    let probe = Note {
        id: NoteId(0),
        start: Tick::ZERO,
        length: Tick::ZERO,
        key: 0,
        velocity: 1.0,
        pan: 0.0,
        muted: false,
        expr: view.new_expression(),
    };
    let color = group_color(&probe, theme(cx).colors.note);
    studio_ui::button(COLOR_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .p_0()
        .w(px(COLOR_SWATCH_WIDTH))
        .h(px(COLOR_SWATCH_HEIGHT))
        .tip(COLOR_TOOLTIP)
        .child(
            div()
                .size_full()
                .rounded(px(studio_ui::CONTROL_CORNER))
                .bg(color),
        )
        .dropdown_menu(move |menu, _, _| color_items(menu, view, &editor))
}

/// FL's event editor target selector: the lane's property with a menu of the
/// others. The tooltip has the full name, which the button may cut off.
pub(crate) fn lane_target(view: PianoView, editor: WeakEntity<Editor>) -> impl IntoElement {
    let label = view.lane.label();
    studio_ui::button(LANE_TARGET_BUTTON_ID)
        .ghost()
        .compact()
        .xsmall()
        .w_full()
        .h(px(LANE_TARGET_HEIGHT))
        .label(label)
        .action_tip(
            format!("{LANE_TARGET_TOOLTIP}: {label}"),
            Some(Rc::new(super::actions::CycleEventTarget)),
        )
        .dropdown_caret(true)
        .dropdown_menu(move |menu, _, _| lane_items(menu, view, &editor))
}
