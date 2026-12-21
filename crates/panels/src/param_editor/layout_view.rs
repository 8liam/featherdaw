//! The layout: a tab strip, sections in a wrapping flow, and the controls.

use std::collections::HashMap;

use gpui::component::Sizable as _;
use gpui::component::button::Button;
use gpui::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui::component::tab::{Tab as TabItem, TabBar};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px,
};
use studio_core::{AutomationTarget, Edit, ProcessorKey};
use studio_plugin::layout::{Control, Display, Item, Section, Tab, Widget, envelope_curve};
use studio_plugin::visual::MeterReading;
use studio_plugin::{ParamDescriptor, ParamId, ParamKind, ProcessorConfig, Readout};
use studio_state::{AppState, create_automation_clip};
use studio_ui::{
    ContextAction, CurveView, Fader, KeyStrip, Knob, KnobSize, Lcd, LcdSize, SampleView, StepStrip,
    StripStep, ThemeColors,
};

use super::config::*;
use super::editable_view::editable_curve;
use super::graph_view::{graph, meter_strip};
use super::types::ParamEditor;
use crate::automation_menu::{CREATE_AUTOMATION, automation_action, link_action};

/// What the controls of one render read.
struct Values<'a> {
    key: ProcessorKey,
    config: &'a ProcessorConfig,
    params: HashMap<ParamId, &'a ParamDescriptor>,
    text: HashMap<ParamId, String>,
    colors: ThemeColors,
    /// The live spectrum, read only when the page shows an analyzer.
    spectrum: Vec<[f32; 2]>,
    /// The loaded sample's peaks, read only when the page shows a sample.
    overview: Option<std::sync::Arc<[f32]>>,
    /// The live meters, read only when the page shows a live display.
    meters: Option<MeterReading>,
    /// Playhead on the page's curves, from a gain readout's cycle.
    playhead: Option<f32>,
}

impl Values<'_> {
    fn value(&self, id: ParamId) -> f64 {
        let default = self.params.get(&id).map_or(0.0, |param| param.default);
        self.config.state.param(id).unwrap_or(default)
    }
}

impl ParamEditor {
    /// The tab strip, when there is more than one tab, and the open tab.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn layout_body(
        &self,
        config: &ProcessorConfig,
        params: &[ParamDescriptor],
        titles: Vec<SharedString>,
        selected: usize,
        page: &Tab,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = self.key;
        let text = shown_text(key, page, cx);
        let controller = AppState::global(cx)
            .engine
            .read(cx)
            .processors()
            .controller(key);
        let spectrum = if has_analyzer(page) {
            controller
                .as_ref()
                .and_then(|controller| controller.spectrum())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let playhead = controller
            .as_ref()
            .and_then(|controller| match controller.readout() {
                Some(Readout::Gain(gain)) => gain.cycle,
                _ => None,
            });
        let overview = if has_sample(page) {
            controller
                .as_ref()
                .and_then(|controller| controller.sample_overview())
        } else {
            None
        };
        let meters = if is_live(page) {
            controller.and_then(|controller| controller.meters())
        } else {
            None
        };
        let values = Values {
            key,
            config,
            params: params.iter().map(|param| (param.id, param)).collect(),
            text,
            colors,
            spectrum,
            overview,
            meters,
            playhead,
        };
        let strip = (titles.len() > 1).then(|| {
            TabBar::new(TABS_ID)
                .small()
                .underline()
                .selected_index(selected)
                .children(titles.into_iter().map(|title| TabItem::new().label(title)))
                .on_click(cx.listener(|this, index: &usize, _, cx| {
                    this.tab = *index;
                    cx.notify();
                }))
        });
        let sections = page
            .sections
            .iter()
            .enumerate()
            .map(|(index, section)| section_box(index, section, &values));
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(strip)
            .child(
                div()
                    .id(BODY_ID)
                    .max_h(px(BODY_MAX_HEIGHT))
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(GAP))
                            .children(sections),
                    ),
            )
            .into_any_element()
    }
}

/// Every display on `page`.
fn displays(page: &Tab) -> impl Iterator<Item = &Display> {
    page.sections
        .iter()
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(display) => Some(display),
            Item::Control(_) => None,
        })
}

/// Whether `page` shows a live analyzer, which reads the spectrum.
fn has_analyzer(page: &Tab) -> bool {
    displays(page).any(|display| matches!(display, Display::Analyzer(_)))
}

/// Whether `page` shows a live display, which needs regular repaints.
pub(super) fn is_live(page: &Tab) -> bool {
    displays(page).any(Display::is_live)
}

/// Whether `page` shows a sample overview.
fn has_sample(page: &Tab) -> bool {
    page.sections
        .iter()
        .flat_map(|section| section.rows.iter().flatten())
        .any(|item| matches!(item, Item::Display(Display::Sample(_))))
}

/// Display text of every parameter on `page`.
fn shown_text(key: ProcessorKey, page: &Tab, cx: &App) -> HashMap<ParamId, String> {
    let ids = page
        .sections
        .iter()
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Control(control) => Some(control.param),
            Item::Display(_) => None,
        });
    param_text(key, ids, cx)
}

/// Display text of the parameters `ids`, from the controller so hosted
/// plugins format their own values.
pub(super) fn param_text(
    key: ProcessorKey,
    ids: impl IntoIterator<Item = ParamId>,
    cx: &App,
) -> HashMap<ParamId, String> {
    let app = AppState::global(cx);
    let host = app.engine.read(cx).processors();
    let project = app.project.read(cx).project();
    let (Some(controller), Some(config)) = (host.controller(key), project.processor(key)) else {
        return HashMap::new();
    };
    ids.into_iter()
        .map(|id| {
            let default = controller
                .params()
                .iter()
                .find(|param| param.id == id)
                .map_or(0.0, |param| param.default);
            let value = config.state.param(id).unwrap_or(default);
            (id, controller.format_value(id, value))
        })
        .collect()
}

fn section_box(index: usize, section: &Section, values: &Values<'_>) -> AnyElement {
    let colors = values.colors;
    let enable = section
        .enable
        .map(|id| led((ENABLE_ID, index), values.key, id, values.value(id), colors));
    let header = div()
        .flex()
        .items_center()
        .gap(px(CONTROL_GAP))
        .children(enable)
        .child(
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(section.title.to_string()),
        );
    let rows = section.rows.iter().map(|row| {
        div()
            .flex()
            .items_start()
            .gap(px(CONTROL_GAP))
            .children(row.iter().map(|item| item_element(item, values)))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(CONTROL_GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
        .child(header)
        .children(rows)
        .into_any_element()
}

fn item_element(item: &Item, values: &Values<'_>) -> AnyElement {
    match item {
        Item::Control(control) => control_element(control, values),
        Item::Display(Display::Analyzer(draw)) => CurveView::new(draw(&|id| values.value(id)))
            .backdrop(values.spectrum.clone())
            .width(px(DISPLAY_WIDTH))
            .height(px(ANALYZER_HEIGHT))
            .into_any_element(),
        Item::Display(Display::Wave(draw)) => CurveView::new(draw(&|id| values.value(id)))
            .bipolar()
            .width(px(WAVE_WIDTH))
            .height(px(DISPLAY_HEIGHT))
            .into_any_element(),
        Item::Display(Display::Steps(draw)) => {
            let steps = draw(&|id| values.value(id))
                .into_iter()
                .map(|cell| StripStep {
                    level: cell.level,
                    on: cell.on,
                    accent: cell.accent,
                    slide: cell.slide,
                    active: cell.active,
                })
                .collect();
            StepStrip::new(steps)
                .width(px(STEPS_WIDTH))
                .height(px(STEPS_HEIGHT))
                .into_any_element()
        }
        Item::Display(Display::Keys(draw)) => {
            let map = draw(&|id| values.value(id));
            KeyStrip::new(map.low, map.high)
                .zones(map.zones)
                .marks(map.marks)
                .width(px(DISPLAY_WIDTH))
                .height(px(KEYS_HEIGHT))
                .into_any_element()
        }
        Item::Display(Display::Sample(draw)) => {
            let marks = draw(&|id| values.value(id));
            let peaks = values.overview.clone().unwrap_or_else(|| Vec::new().into());
            SampleView::new(peaks)
                .span(marks.start, marks.end)
                .looped(marks.looped)
                .reversed(marks.reversed)
                .region(marks.region)
                .width(px(DISPLAY_WIDTH))
                .height(px(SAMPLE_HEIGHT))
                .into_any_element()
        }
        Item::Display(Display::Graph { draw, style }) => {
            graph(draw(&|id| values.value(id)), *style, values.meters)
        }
        Item::Display(Display::Editable(curve)) => editable_curve(
            *curve,
            values.key,
            values.config,
            values
                .params
                .iter()
                .map(|(id, param)| (*id, param.default))
                .collect(),
            values.playhead,
            values.colors,
        ),
        Item::Display(Display::Meters(set)) => {
            meter_strip(*set, values.meters.unwrap_or_default(), values.colors)
        }
        Item::Display(display) => {
            let points = match *display {
                Display::Envelope {
                    attack,
                    decay,
                    sustain,
                    release,
                } => envelope_curve(
                    values.value(attack),
                    values.value(decay),
                    values.value(sustain),
                    values.value(release),
                ),
                Display::Curve(draw)
                | Display::Analyzer(draw)
                | Display::Wave(draw)
                | Display::Graph { draw, .. } => draw(&|id| values.value(id)),
                Display::Steps(_) | Display::Keys(_) | Display::Sample(_) => Vec::new(),
                Display::Meters(_) | Display::Editable(_) => return div().into_any_element(),
            };
            CurveView::new(points)
                .playhead(values.playhead)
                .width(px(DISPLAY_WIDTH))
                .height(px(DISPLAY_HEIGHT))
                .into_any_element()
        }
    }
}

fn control_element(control: &Control, values: &Values<'_>) -> AnyElement {
    let Some(param) = values.params.get(&control.param).copied().cloned() else {
        return div().into_any_element();
    };
    let (key, colors) = (values.key, values.colors);
    let value = values.value(param.id);
    let text = values.text.get(&param.id).cloned().unwrap_or_default();
    let label = control.label.to_string();
    match control.widget {
        Widget::Knob => labeled(
            knob(key, param, value).into_any_element(),
            label,
            text,
            CELL_WIDTH,
            colors,
        ),
        Widget::Slider => labeled(
            slider(key, param, value).into_any_element(),
            label,
            text,
            CELL_WIDTH,
            colors,
        ),
        Widget::Lcd => automatable(
            key,
            param.id,
            labeled(
                lcd(key, param, text),
                label,
                String::new(),
                CELL_WIDTH,
                colors,
            ),
        ),
        Widget::Choice => automatable(
            key,
            param.id,
            labeled(
                choice(key, param, value, text, CHOICE_WIDTH),
                label,
                String::new(),
                CHOICE_WIDTH,
                colors,
            ),
        ),
        Widget::Toggle => {
            let id = param.id;
            let toggle = div()
                .flex()
                .items_center()
                .gap(px(CONTROL_GAP))
                .child(led((TOGGLE_ID, id.0 as usize), key, id, value, colors))
                .child(div().text_xs().child(label))
                .into_any_element();
            automatable(key, id, toggle)
        }
    }
}

/// `element` with the "Create automation clip" right-click menu that knobs
/// and faders carry themselves.
pub(super) fn automatable(key: ProcessorKey, param: ParamId, element: AnyElement) -> AnyElement {
    let target = AutomationTarget::Processor { owner: key, param };
    div()
        .id((AUTOMATE_ID, param.0 as usize))
        .child(element)
        .context_menu(move |menu, _, _| {
            menu.item(
                PopupMenuItem::new(CREATE_AUTOMATION).on_click(move |_, _, cx| {
                    create_automation_clip(target, cx);
                }),
            )
        })
        .into_any_element()
}

/// A control with its name under it and, for knobs and faders, its value.
pub(super) fn labeled(
    element: AnyElement,
    label: String,
    text: String,
    width: f32,
    colors: ThemeColors,
) -> AnyElement {
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .child(element)
        .child(
            div()
                .w_full()
                .text_xs()
                .text_center()
                .line_height(px(NAME_LINE))
                .line_clamp(NAME_LINES)
                .child(label),
        )
        .when(!text.is_empty(), |cell| {
            cell.child(
                div()
                    .w_full()
                    .text_center()
                    .text_xs()
                    .truncate()
                    .text_color(colors.text_muted)
                    .child(text),
            )
        })
        .into_any_element()
}

fn automation(key: ProcessorKey, param: ParamId) -> ContextAction {
    automation_action(
        CREATE_AUTOMATION,
        AutomationTarget::Processor { owner: key, param },
    )
}

/// Moves the engine while a control is dragged and names the value.
fn preview(key: ProcessorKey, param: &ParamDescriptor, position: f32, cx: &mut App) {
    let id = param.id;
    let value = param.from_normalized(f64::from(position));
    let engine = AppState::global(cx).engine.clone();
    let shown = engine.update(cx, |engine, _| {
        engine.set_processor_param(key, id, value);
        engine
            .processors()
            .controller(key)
            .map(|controller| controller.format_value(id, value))
    });
    if let Some(shown) = shown {
        hint(format!("{} {shown}", param.name), cx);
    }
}

pub(super) fn set(key: ProcessorKey, id: ParamId, value: f64, cx: &mut App) {
    apply(
        Edit::SetProcessorParam {
            target: key,
            param: id,
            value: Some(value),
        },
        cx,
    );
}

pub(super) fn knob(key: ProcessorKey, param: ParamDescriptor, value: f64) -> Knob {
    let (live, id) = (param.clone(), param.id);
    let bipolar = param.min < 0.0 && param.max > 0.0;
    Knob::new((PARAM_ID, id.0 as usize), param.to_normalized(value) as f32)
        .default_value(param.to_normalized(param.default) as f32)
        .bipolar(bipolar)
        .size(KnobSize::Large)
        .label(param.name.to_string().into())
        .context_action(automation(key, id))
        .context_action(link_action(AutomationTarget::Processor {
            owner: key,
            param: id,
        }))
        .on_change(move |position, _, cx| preview(key, &live, position, cx))
        .on_commit(move |position, _, cx| {
            set(key, id, param.from_normalized(f64::from(position)), cx);
        })
}

pub(super) fn slider(key: ProcessorKey, param: ParamDescriptor, value: f64) -> Fader {
    let (live, id) = (param.clone(), param.id);
    Fader::new((PARAM_ID, id.0 as usize), param.to_normalized(value) as f32)
        .default_value(param.to_normalized(param.default) as f32)
        .height(px(SLIDER_HEIGHT))
        .context_action(automation(key, id))
        .context_action(link_action(AutomationTarget::Processor {
            owner: key,
            param: id,
        }))
        .on_change(move |position, _, cx| preview(key, &live, position, cx))
        .on_commit(move |position, _, cx| {
            set(key, id, param.from_normalized(f64::from(position)), cx);
        })
}

/// A value display stepped by dragging or clicking its edges.
pub(super) fn lcd(key: ProcessorKey, param: ParamDescriptor, text: String) -> AnyElement {
    let step = if param.is_discrete() {
        1.0
    } else {
        (param.max - param.min) / LCD_CONTINUOUS_STEPS
    };
    let id = param.id;
    let change = move |delta: i32, cx: &mut App| {
        // Read the value now: drags send many steps before a render.
        let current = AppState::global(cx)
            .project
            .read(cx)
            .project()
            .processor(key)
            .and_then(|config| config.state.param(id))
            .unwrap_or(param.default);
        let next = param.clamp(current + f64::from(delta) * step);
        if next != current {
            set(key, id, next, cx);
        }
    };
    let drag = change.clone();
    Lcd::new((LCD_ID, id.0 as usize), text.into())
        .min_chars(LCD_CHARS)
        .size(LcdSize::Compact)
        .on_drag(move |delta, _, cx| drag(delta, cx))
        .on_step(move |delta, _, cx| change(delta, cx))
        .into_any_element()
}

/// A dropdown of a choice parameter's labels.
pub(super) fn choice(
    key: ProcessorKey,
    param: ParamDescriptor,
    value: f64,
    text: String,
    width: f32,
) -> AnyElement {
    let id = param.id;
    let labels: Vec<SharedString> = match &param.kind {
        ParamKind::Choice { labels } => labels
            .iter()
            .map(|label| SharedString::from(label.to_string()))
            .collect(),
        _ => Vec::new(),
    };
    let selected = (value - param.min).round().max(0.0) as usize;
    let min = param.min;
    Button::new((CHOICE_ID, id.0 as usize))
        .xsmall()
        .w(px(width))
        .label(text)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            menu = menu.scrollable(true).max_h(px(PRESET_MENU_HEIGHT));
            for (index, label) in labels.iter().enumerate() {
                menu = menu.item(
                    PopupMenuItem::new(label.clone())
                        .checked(index == selected)
                        .on_click(move |_, _, cx| set(key, id, min + index as f64, cx)),
                );
            }
            menu
        })
        .into_any_element()
}

/// An FL-style LED switch.
pub(super) fn led(
    element: impl Into<gpui::ElementId>,
    key: ProcessorKey,
    id: ParamId,
    value: f64,
    colors: ThemeColors,
) -> AnyElement {
    let on = value > 0.5;
    div()
        .id(element.into())
        .size(px(LED_SIZE))
        .flex_shrink_0()
        .rounded(px(LED_CORNER))
        .border_1()
        .border_color(colors.border)
        .bg(if on { colors.led_on } else { colors.led_off })
        .cursor_pointer()
        .on_click(move |_, _, cx| set(key, id, if on { 0.0 } else { 1.0 }, cx))
        .into_any_element()
}

pub(super) fn hint(message: String, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| state.set_hint(message, cx));
}

pub(super) fn apply(edit: Edit, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        hint(error.to_string(), cx);
    }
}
