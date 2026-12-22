//! Controls of the Prism editor, each bound to a parameter by name. They
//! reuse the generic editor's knobs, LCDs, dropdowns and switches, so
//! automation, undo and presets work the same; a name this Prism does not
//! have keeps its space but shows nothing to edit.

use std::collections::HashMap;

use gpui::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use studio_core::ProcessorKey;
use studio_plugin::{ParamDescriptor, ParamId, ParamKind, ProcessorConfig};
use studio_ui::ControlExt as _;
use studio_ui::{KnobSize, ThemeColors};

use super::config::*;
use super::lookup::{ParamIndex, choice_index, choice_labels};
use crate::param_editor::layout_view::{automatable, choice, knob, lcd, led, set, slider};

/// What the controls of one render read.
pub(super) struct View<'a> {
    pub key: ProcessorKey,
    pub config: &'a ProcessorConfig,
    pub index: ParamIndex<'a>,
    pub text: HashMap<ParamId, String>,
    pub theme: ThemeColors,
    pub palette: Palette,
    /// Values of controls under drag.
    pub live: Vec<(ParamId, f64)>,
}

impl<'a> View<'a> {
    pub(super) fn param(&self, name: &str) -> Option<&'a ParamDescriptor> {
        self.index.get(name)
    }

    /// The value of `param` under drag, else in the project, else its
    /// default.
    pub(super) fn value_of(&self, param: &ParamDescriptor) -> f64 {
        if let Some((_, value)) = self.live.iter().find(|(id, _)| *id == param.id) {
            return *value;
        }
        self.config.state.param(param.id).unwrap_or(param.default)
    }

    /// The value of the parameter called `name`, if Prism has it.
    pub(super) fn value(&self, name: &str) -> Option<f64> {
        self.param(name).map(|param| self.value_of(param))
    }

    /// Whether the switch called `name` is on. A missing switch reads off.
    pub(super) fn is_on(&self, name: &str) -> bool {
        self.value(name).is_some_and(|value| value > 0.5)
    }

    fn text(&self, param: &ParamDescriptor) -> String {
        self.text.get(&param.id).cloned().unwrap_or_default()
    }
}

/// A small caption.
pub(super) fn caption(palette: Palette, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_xs()
        .line_height(px(LINE))
        .text_color(palette.muted)
        .child(text.into())
}

/// A control over its name and, for knobs, its value.
fn cell(
    palette: Palette,
    control: AnyElement,
    label: &str,
    value: String,
    width: f32,
) -> AnyElement {
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(1.0))
        .child(control)
        .child(
            caption(palette, label.to_owned())
                .w_full()
                .text_center()
                .truncate(),
        )
        .when(!value.is_empty(), |cell| {
            // A value such as "6.00 kHz" is wider than its cell. It runs
            // evenly past both sides, into the gaps, and is never cut.
            let selector = label.to_owned();
            cell.child(
                div().w_full().flex().justify_center().child(
                    div()
                        .debug_selector(move || format!("{VALUE_ID}-{selector}"))
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .text_xs()
                        .line_height(px(LINE))
                        .text_color(palette.text)
                        .child(value),
                ),
            )
        })
        .into_any_element()
}

/// The space of a control whose parameter is missing.
fn missing(palette: Palette, label: &str, width: f32) -> AnyElement {
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(1.0))
        .opacity(MISSING_OPACITY)
        .child(div().h(px(KNOB_SPACE)))
        .child(
            caption(palette, label.to_owned())
                .w_full()
                .text_center()
                .truncate(),
        )
        .into_any_element()
}

/// A knob for `name`.
pub(super) fn knob_cell(view: &View<'_>, name: &str, label: &str) -> AnyElement {
    let Some(param) = view.param(name) else {
        return missing(view.palette, label, CELL_WIDTH);
    };
    let value = view.value_of(param);
    let control = knob(view.key, param.clone(), value)
        .size(KnobSize::Small)
        .colors(view.theme)
        .into_any_element();
    cell(view.palette, control, label, view.text(param), CELL_WIDTH)
}

/// A vertical fader for `name`.
pub(super) fn fader_cell(view: &View<'_>, name: &str, label: &str) -> AnyElement {
    let Some(param) = view.param(name) else {
        return missing(view.palette, label, CELL_WIDTH);
    };
    let value = view.value_of(param);
    let control = slider(view.key, param.clone(), value, view.text(param))
        .colors(view.theme)
        .into_any_element();
    cell(view.palette, control, label, view.text(param), CELL_WIDTH)
}

/// A dragged value display for `name`.
pub(super) fn lcd_cell(view: &View<'_>, name: &str, label: &str) -> AnyElement {
    let Some(param) = view.param(name) else {
        return missing(view.palette, label, CELL_WIDTH);
    };
    let control = lcd(view.key, param.clone(), view.text(param));
    automatable(
        view.key,
        param.id,
        cell(view.palette, control, label, String::new(), CELL_WIDTH),
    )
}

/// A dragged value display for `name`, without its name.
pub(super) fn lcd_only(view: &View<'_>, name: &str) -> AnyElement {
    let Some(param) = view.param(name) else {
        return div().into_any_element();
    };
    let control = lcd(view.key, param.clone(), view.text(param));
    automatable(view.key, param.id, control)
}

/// A dropdown of `name`'s choices, `width` wide.
pub(super) fn choice_cell(view: &View<'_>, name: &str, width: f32) -> AnyElement {
    let Some(param) = view.param(name) else {
        return div().w(px(width)).h(px(BUTTON_HEIGHT)).into_any_element();
    };
    let value = view.value_of(param);
    automatable(
        view.key,
        param.id,
        choice(view.key, param.clone(), value, view.text(param), width),
    )
}

/// A dropdown with its name under it.
pub(super) fn labeled_choice(view: &View<'_>, name: &str, label: &str, width: f32) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(1.0))
        .when(view.param(name).is_none(), |cell| {
            cell.opacity(MISSING_OPACITY)
        })
        .child(choice_cell(view, name, width))
        .child(caption(view.palette, label.to_owned()))
        .into_any_element()
}

/// An LED switch for `name`, with `label` beside it.
pub(super) fn switch(view: &View<'_>, name: &str, label: &str) -> AnyElement {
    let text = div()
        .text_xs()
        .text_color(view.palette.text)
        .child(label.to_owned());
    let Some(param) = view.param(name) else {
        return div()
            .flex()
            .items_center()
            .opacity(MISSING_OPACITY)
            .child(text)
            .into_any_element();
    };
    let value = view.value_of(param);
    let toggle = div()
        .flex()
        .items_center()
        .gap(px(CELL_GAP))
        .child(led(
            (SEGMENT_ID, param.id.0 as usize * SEGMENT_STRIDE),
            view.key,
            param.id,
            label.to_owned().into(),
            value,
            view.theme,
        ))
        .child(text)
        .into_any_element();
    automatable(view.key, param.id, toggle)
}

/// One button per choice of `name`, the current one lit. `labels` replace
/// the parameter's own labels when given.
pub(super) fn segments(view: &View<'_>, name: &str, labels: Option<&[&str]>) -> AnyElement {
    let Some(param) = view.param(name) else {
        return div().into_any_element();
    };
    let own = choice_labels(param);
    let shown = labels.unwrap_or(&own);
    let current = choice_index(param, view.value_of(param));
    let (key, id, min) = (view.key, param.id, param.min);
    let buttons = shown.iter().enumerate().map(|(index, label)| {
        button(
            (SEGMENT_ID, id.0 as usize * SEGMENT_STRIDE + index + 1),
            label,
            index == current,
            SEGMENT_WIDTH,
            view.theme,
        )
        .on_click(move |_, _, cx| set(key, id, min + index as f64, cx))
    });
    automatable(
        key,
        id,
        div()
            .flex()
            .gap(px(1.0))
            .children(buttons)
            .into_any_element(),
    )
}

/// A flat button at least `width` wide, lit when `active`.
pub(super) fn button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    active: bool,
    width: f32,
    colors: ThemeColors,
) -> gpui::Stateful<gpui::Div> {
    let palette = Palette::of(colors);
    div()
        .id(id.into())
        .min_w(px(width))
        .flex_shrink_0()
        .px(px(BUTTON_PADDING))
        .h(px(BUTTON_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(CORNER / 2.0))
        .text_xs()
        .cursor_pointer()
        .control_in(Role::Button, colors)
        .aria_label(label.to_owned())
        .aria_toggled(active.into())
        .bg(if active {
            palette.accent
        } else {
            palette.button
        })
        .text_color(if active {
            palette.accent_ink
        } else {
            palette.text
        })
        .child(label.to_owned())
}

/// The control that suits `name`'s kind: a switch, a dropdown, an LCD for
/// whole numbers or a knob.
pub(super) fn control(view: &View<'_>, name: &str, label: &str) -> AnyElement {
    match view.param(name).map(|param| &param.kind) {
        Some(ParamKind::Toggle) => switch(view, name, label),
        Some(ParamKind::Choice { .. }) => labeled_choice(view, name, label, MOD_CHOICE_WIDTH),
        Some(ParamKind::Stepped { .. }) => lcd_cell(view, name, label),
        Some(ParamKind::Continuous { .. }) | None => knob_cell(view, name, label),
    }
}

/// A row of controls.
pub(super) fn row() -> gpui::Div {
    div().flex().items_start().gap(px(CELL_GAP))
}

/// A titled box around `body`. `on` names its switch, shown before the
/// title; a box whose switch is off is dimmed, and one whose switch Prism
/// lacks dimmer still.
pub(super) fn strip(
    view: &View<'_>,
    title: &str,
    on: Option<&str>,
    body: impl IntoElement,
) -> gpui::Div {
    let switch = on.map(|name| switch(view, name, title));
    let opacity = match on {
        Some(name) if view.param(name).is_none() => MISSING_OPACITY,
        Some(name) if !view.is_on(name) => OFF_OPACITY,
        _ => 1.0,
    };
    let header = match switch {
        Some(switch) => switch,
        None => div()
            .text_xs()
            .text_color(view.palette.text)
            .child(title.to_owned())
            .into_any_element(),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(CELL_GAP))
        .p(px(PADDING))
        .rounded(px(CORNER))
        .bg(view.palette.strip)
        .border_1()
        .border_color(view.palette.border)
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(CELL_GAP))
                .opacity(opacity)
                .child(body),
        )
}
