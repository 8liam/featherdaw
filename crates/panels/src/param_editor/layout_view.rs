//! The layout: a tab strip, sections packed into rows that fill the page,
//! and the controls.

use std::collections::HashMap;

use gpui::component::Sizable as _;
use gpui::component::button::Button;
use gpui::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui::component::tab::TabBar;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px,
};
use studio_core::{AutomationTarget, Edit, ProcessorKey};
use studio_plugin::layout::{
    Column, Control, Display, Item, LayoutWidth, PackRules, Section, Tab, Widget, envelope_curve,
    pack,
};
use studio_plugin::visual::MeterReading;
use studio_plugin::{ParamDescriptor, ParamId, ParamKind, ProcessorConfig, Readout};
use studio_state::{AppState, create_automation_clip};
use studio_ui::ControlExt as _;
use studio_ui::{
    ContextAction, CurveView, Fader, KeyStrip, Knob, KnobSize, Lcd, LcdSize, SampleView, StepStrip,
    StripStep, ThemeColors,
};

use super::config::*;
use super::editable_view::editable_curve;
use super::frames_view::frame_stack;
use super::graph_view::{graph, meter_strip};
use super::live::LiveParams;
use super::measure::{
    columns, display_size, fills_height, grid_width, is_control_row, section_size, span,
};
use super::point_view::{PointParams, point_curve};
use super::split_view::split_curve;
use super::types::ParamEditor;
use super::weave::{link_param, unlink_param};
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
    /// Frames of the wavetable file each oscillator on the page imports.
    imported: HashMap<usize, std::sync::Arc<[Vec<f32>]>>,
    /// The live meters, read only when the page shows a live display.
    meters: Option<MeterReading>,
    /// Playhead on the page's curves, from a gain readout's cycle.
    playhead: Option<f32>,
    /// Values of controls under drag, newer than the project's.
    live: Vec<(ParamId, f64)>,
}

impl Values<'_> {
    fn value(&self, id: ParamId) -> f64 {
        if let Some((_, value)) = self.live.iter().find(|(live, _)| *live == id) {
            return *value;
        }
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
        width: LayoutWidth,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = self.key;
        let live = LiveParams::of(cx, key);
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
        let imported = displays(page)
            .filter_map(|display| match display {
                Display::Frames { oscillator, .. } => {
                    let frames = controller.as_ref()?.imported_frames(*oscillator)?;
                    Some((*oscillator, frames))
                }
                _ => None,
            })
            .collect();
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
            imported,
            meters,
            playhead,
            live,
        };
        let strip = (titles.len() > 1).then(|| {
            TabBar::new(TABS_ID)
                .small()
                .underline()
                .selected_index(selected)
                .children(titles.into_iter().map(|title| studio_ui::tab(title, cx)))
                .on_click(cx.listener(|this, index: &usize, _, cx| {
                    this.tab = *index;
                    cx.notify();
                }))
        });
        let rows = page_rows(page, width, &values);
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
                    .child(div().flex().flex_col().gap(px(GAP)).children(rows)),
            )
            .into_any_element()
    }
}

/// The page's sections packed into rows that fill its width. Sections of a
/// row stretch to its height; small ones stack in a side column.
fn page_rows(page: &Tab, width: LayoutWidth, values: &Values<'_>) -> Vec<AnyElement> {
    let sizes: Vec<_> = page.sections.iter().map(section_size).collect();
    let rules = PackRules {
        width: dialog_width(width) - 2.0 * DIALOG_INSET,
        gap: GAP,
        side_max: SIDE_MAX,
        stack_slack: STACK_SLACK,
        squeeze: SQUEEZE,
    };
    pack(&sizes, rules)
        .into_iter()
        .map(|row| {
            div()
                .flex()
                .items_stretch()
                .gap(px(GAP))
                .w_full()
                .children(
                    row.columns
                        .iter()
                        .map(|column| column_element(column, page, values)),
                )
                .into_any_element()
        })
        .collect()
}

/// One column of a packed row: its sections, sharing its height.
fn column_element(column: &Column, page: &Tab, values: &Values<'_>) -> AnyElement {
    let sections = column.sections.iter().filter_map(|place| {
        let section = page.sections.get(place.section)?;
        Some(section_box(place.section, section, values))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .flex_basis(px(column.width))
        .flex_grow(1.0)
        .flex_shrink(1.0)
        .min_w_0()
        .children(sections)
        .into_any_element()
}

/// Dialog width for a layout width hint.
pub(super) fn dialog_width(width: LayoutWidth) -> f32 {
    match width {
        LayoutWidth::Narrow => NARROW_WIDTH,
        LayoutWidth::Medium => MEDIUM_WIDTH,
        LayoutWidth::Wide => WIDE_WIDTH,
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
    displays(page)
        .any(|display| matches!(display, Display::Analyzer(_) | Display::Crossovers { .. }))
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
    let enable = section.enable.map(|id| {
        led(
            (ENABLE_ID, index),
            values.key,
            id,
            section.title.to_string().into(),
            values.value(id),
            colors,
        )
    });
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
    let grid = columns(section);
    let rows = section
        .rows
        .iter()
        .map(|row| row_element(row, grid, values));
    div()
        .flex()
        .flex_col()
        .flex_1()
        .gap(px(CONTROL_GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(CONTROL_GAP))
                .children(rows),
        )
        .into_any_element()
}

/// A row of a section. Controls sit on the section's grid of `grid`
/// columns, so they line up from row to row; pictures stretch across.
fn row_element(row: &[Item], grid: u16, values: &Values<'_>) -> AnyElement {
    if grid > 0 && is_control_row(row) {
        let cells = row.iter().map(|item| {
            let (span, element) = match item {
                Item::Control(control) => (
                    span(control.widget, &control.label),
                    control_element(control, values),
                ),
                Item::Display(_) => (1, item_element(item, false, values)),
            };
            // Switches have no name under them, so they centre on the row.
            let switch = matches!(item, Item::Control(control) if control.widget == Widget::Toggle);
            div()
                .col_span(span)
                .flex()
                .flex_col()
                .when(switch, |cell| cell.justify_center())
                .child(element)
        });
        return div()
            .grid()
            .grid_cols(grid)
            .w_full()
            .max_w(px(grid_width(grid, CELL_MAX_WIDTH)))
            .mx_auto()
            .gap(px(CONTROL_GAP))
            .children(cells)
            .into_any_element();
    }
    // A row with a picture that fills grows taller with its section, up to
    // `PICTURE_STRETCH` times its own height.
    let fills = row
        .iter()
        .any(|item| matches!(item, Item::Display(display) if fills_height(display)));
    let height = row
        .iter()
        .filter_map(|item| match item {
            Item::Display(display) => Some(display_size(display).height),
            Item::Control(_) => None,
        })
        .fold(0.0, f32::max);
    let entries = row.iter().map(|item| {
        let fill = matches!(item, Item::Display(display) if fills && fills_height(display));
        let cell = div()
            .flex()
            .flex_col()
            .when(!fill, |cell| cell.justify_center())
            .child(item_element(item, fill, values));
        match item {
            Item::Display(display) if display_size(display).grows => cell
                .flex_1()
                .min_w(px(display_size(display).min))
                .into_any_element(),
            Item::Control(control) => cell
                .w(px(
                    f32::from(span(control.widget, &control.label)) * CELL_WIDTH
                ))
                .flex_shrink_0()
                .into_any_element(),
            Item::Display(_) => cell.flex_shrink_0().into_any_element(),
        }
    });
    div()
        .flex()
        .justify_center()
        .gap(px(CONTROL_GAP))
        .map(|row| {
            if fills {
                row.flex_1()
                    .items_stretch()
                    .min_h(px(height))
                    .max_h(px(height * PICTURE_STRETCH))
            } else {
                row.items_center()
            }
        })
        .children(entries)
        .into_any_element()
}

/// The element of `item`. A picture that can `fill` grows to its cell's
/// height.
fn item_element(item: &Item, fill: bool, values: &Values<'_>) -> AnyElement {
    let curve = |view: CurveView| if fill { view.fill_height() } else { view };
    match item {
        Item::Control(control) => control_element(control, values),
        Item::Display(Display::Analyzer(draw)) => curve(
            CurveView::new(draw(&|id| values.value(id)))
                .backdrop(values.spectrum.clone())
                .height(px(ANALYZER_HEIGHT)),
        )
        .into_any_element(),
        Item::Display(Display::Wave(draw)) => curve(
            CurveView::new(draw(&|id| values.value(id)))
                .bipolar()
                .height(px(DISPLAY_HEIGHT)),
        )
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
                .height(px(STEPS_HEIGHT))
                .into_any_element()
        }
        Item::Display(Display::Keys(draw)) => {
            let map = draw(&|id| values.value(id));
            KeyStrip::new(map.low, map.high)
                .zones(map.zones)
                .marks(map.marks)
                .height(px(KEYS_HEIGHT))
                .into_any_element()
        }
        Item::Display(Display::Sample(draw)) => {
            let marks = draw(&|id| values.value(id));
            let peaks = values.overview.clone().unwrap_or_else(|| Vec::new().into());
            let view = SampleView::new(peaks)
                .span(marks.start, marks.end)
                .looped(marks.looped)
                .reversed(marks.reversed)
                .region(marks.region)
                .height(px(SAMPLE_HEIGHT));
            if fill { view.fill_height() } else { view }.into_any_element()
        }
        Item::Display(Display::Frames { draw, oscillator }) => {
            let imported = values.imported.get(oscillator).map(AsRef::as_ref);
            frame_stack(draw(&|id| values.value(id), imported), values.colors, fill)
        }
        Item::Display(Display::Crossovers { draw, splits }) => {
            let value = |id| values.value(id);
            let params = splits(&value)
                .iter()
                .filter_map(|id| values.params.get(id).copied().cloned())
                .collect();
            split_curve(
                values.key,
                draw(&value),
                values.spectrum.clone(),
                params,
                value,
                fill,
            )
        }
        Item::Display(Display::Points { draw, handles }) => {
            let value = |id| values.value(id);
            let points = handles
                .iter()
                .filter_map(|handle| {
                    PointParams::of(*handle, |id| values.params.get(&id).copied().cloned())
                })
                .collect();
            point_curve(
                values.key,
                draw(&value),
                points,
                value,
                values.playhead,
                fill,
            )
        }
        Item::Display(Display::Graph { draw, style }) => {
            graph(draw(&|id| values.value(id)), *style, values.meters, fill)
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
            let points = match display {
                Display::Envelope {
                    attack,
                    decay,
                    sustain,
                    release,
                } => envelope_curve(
                    values.value(*attack),
                    values.value(*decay),
                    values.value(*sustain),
                    values.value(*release),
                ),
                Display::Curve(draw)
                | Display::Points { draw, .. }
                | Display::Analyzer(draw)
                | Display::Crossovers { draw, .. }
                | Display::Wave(draw)
                | Display::Graph { draw, .. } => draw(&|id| values.value(id)),
                Display::Steps(_)
                | Display::Keys(_)
                | Display::Frames { .. }
                | Display::Sample(_) => Vec::new(),
                Display::Meters(_) | Display::Editable(_) => return div().into_any_element(),
            };
            curve(
                CurveView::new(points)
                    .playhead(values.playhead)
                    .height(px(DISPLAY_HEIGHT)),
            )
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
            slider(key, param, value, text.clone()).into_any_element(),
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
                grid_choice(key, param, value, text),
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
                .justify_center()
                .gap(px(CONTROL_GAP))
                .child(led(
                    (TOGGLE_ID, id.0 as usize),
                    key,
                    id,
                    label.clone().into(),
                    value,
                    colors,
                ))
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
    // Full width, so a name under the control wraps at the cell's width
    // rather than the narrower control's.
    div()
        .id((AUTOMATE_ID, param.0 as usize))
        .w_full()
        .child(element)
        .context_menu(move |menu, _, _| {
            if key.node().is_some() {
                return MACRO_ACTIONS.into_iter().fold(menu, |menu, (label, knob)| {
                    menu.item(
                        PopupMenuItem::new(label)
                            .on_click(move |_, _, cx| map_macro(key, param, knob, cx)),
                    )
                });
            }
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
        .w_full()
        .max_w(px(width))
        .mx_auto()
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

/// The right-click menu of a knob or fader. A plugin in a chain is moved
/// from outside through the chain's macros, so its controls map to those.
fn param_actions(key: ProcessorKey, param: ParamId) -> Vec<ContextAction> {
    if key.node().is_some() {
        return MACRO_ACTIONS
            .into_iter()
            .map(|(label, knob)| {
                ContextAction::new(label, move |_, cx| map_macro(key, param, knob, cx))
            })
            .collect();
    }
    let target = AutomationTarget::Processor { owner: key, param };
    vec![
        automation_action(CREATE_AUTOMATION, target),
        link_action(target),
    ]
}

/// Maps a parameter of a plugin in a chain to a macro, or frees it.
fn map_macro(key: ProcessorKey, param: ParamId, knob: Option<usize>, cx: &mut App) {
    match knob {
        Some(knob) => link_param(key, param, knob, cx),
        None => unlink_param(key, param, cx),
    }
}

/// Moves the engine while a control is dragged and names the value.
fn preview(key: ProcessorKey, param: &ParamDescriptor, position: f32, cx: &mut App) {
    let value = param.from_normalized(f64::from(position));
    if let Some(shown) = preview_value(key, param, value, cx) {
        hint(shown, cx);
    }
}

/// Moves the picture and the engine to `value` of `param` while it is
/// dragged, and returns its name and shown value.
pub(super) fn preview_value(
    key: ProcessorKey,
    param: &ParamDescriptor,
    value: f64,
    cx: &mut App,
) -> Option<String> {
    let id = param.id;
    LiveParams::set(key, id, value, cx);
    let engine = AppState::global(cx).engine.clone();
    let shown = engine.update(cx, |engine, _| {
        engine.set_processor_param(key, id, value);
        engine
            .processors()
            .controller(key)
            .map(|controller| controller.format_value(id, value))
    });
    shown.map(|shown| format!("{} {shown}", param.name))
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
    let knob = Knob::new((PARAM_ID, id.0 as usize), param.to_normalized(value) as f32)
        .default_value(param.to_normalized(param.default) as f32)
        .bipolar(bipolar)
        .step(setting_step(&param))
        .size(KnobSize::Large)
        .label(param.name.to_string().into())
        .on_change(move |position, _, cx| preview(key, &live, position, cx))
        .on_commit(move |position, _, cx| {
            LiveParams::clear(key, id, cx);
            set(key, id, param.from_normalized(f64::from(position)), cx);
        });
    param_actions(key, id)
        .into_iter()
        .fold(knob, Knob::context_action)
}

/// Distance on a control between two settings of `param`, or zero for one
/// that takes any value.
fn setting_step(param: &ParamDescriptor) -> f32 {
    let span = (param.max - param.min).abs();
    if param.is_discrete() && span > 0.0 {
        span.recip() as f32
    } else {
        0.0
    }
}

pub(super) fn slider(key: ProcessorKey, param: ParamDescriptor, value: f64, text: String) -> Fader {
    let (live, id) = (param.clone(), param.id);
    let fader = Fader::new((PARAM_ID, id.0 as usize), param.to_normalized(value) as f32)
        .label(param.name.to_string())
        .value_text(move |_| text.clone().into())
        .step(setting_step(&param))
        .default_value(param.to_normalized(param.default) as f32)
        .height(px(SLIDER_HEIGHT))
        .on_change(move |position, _, cx| preview(key, &live, position, cx))
        .on_commit(move |position, _, cx| {
            LiveParams::clear(key, id, cx);
            set(key, id, param.from_normalized(f64::from(position)), cx);
        });
    param_actions(key, id)
        .into_iter()
        .fold(fader, Fader::context_action)
}

/// A value display stepped by dragging or clicking its edges.
pub(super) fn lcd(key: ProcessorKey, param: ParamDescriptor, text: String) -> AnyElement {
    let step = if param.is_discrete() {
        1.0
    } else {
        (param.max - param.min) / LCD_CONTINUOUS_STEPS
    };
    let id = param.id;
    let name = param.name.to_string();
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
        .label(name)
        .min_chars(LCD_CHARS)
        .size(LcdSize::Compact)
        .on_drag(move |delta, _, cx| drag(delta, cx))
        .on_step(move |delta, _, cx| change(delta, cx))
        .into_any_element()
}

/// A dropdown of a choice parameter's labels, `width` wide.
pub(super) fn choice(
    key: ProcessorKey,
    param: ParamDescriptor,
    value: f64,
    text: String,
    width: f32,
) -> AnyElement {
    choice_button(key, param, value, text, |button| button.w(px(width)))
}

/// A dropdown that fills its grid cell, up to `CHOICE_WIDTH`.
fn grid_choice(key: ProcessorKey, param: ParamDescriptor, value: f64, text: String) -> AnyElement {
    choice_button(key, param, value, text, |button| {
        button.w_full().max_w(px(CHOICE_WIDTH))
    })
}

fn choice_button(
    key: ProcessorKey,
    param: ParamDescriptor,
    value: f64,
    text: String,
    size: impl FnOnce(Button) -> Button,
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
    size(studio_ui::button((CHOICE_ID, id.0 as usize)).xsmall())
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
    label: SharedString,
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
        .control_in(Role::Switch, colors)
        .aria_label(label)
        .aria_toggled(on.into())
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
