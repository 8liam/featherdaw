//! The top of the OSC page: the oscillators with their wavetables, sub and
//! noise, and the two filters with their response curves.

use gpui::{
    AnyElement, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div,
    px,
};
use studio_plugin::builtin::prism_preview::{filter_response, table_cycle};

use super::config::*;
use super::draw;
use super::lookup::{choice_index, choice_labels, routes_to, toggled_route};
use super::widgets::*;
use crate::param_editor::layout_view::set;

/// Oscillators, then sub and noise, beside the filters.
pub(super) fn top(view: &View<'_>) -> AnyElement {
    let sources = div()
        .w(px(OSC_COLUMN_WIDTH))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .children(OSCILLATORS.iter().map(|name| oscillator(view, name)))
        .child(
            div()
                .flex()
                .gap(px(GAP))
                .child(sub(view).flex_1())
                .child(noise(view).flex_1()),
        );
    let filters = div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .children((0..FILTERS.len()).map(|index| filter_strip(view, index)))
        .child(strip(
            view,
            ROUTING_TITLE,
            None,
            segments(view, FILTER_ROUTING, None),
        ));
    div()
        .flex()
        .gap(px(GAP))
        .child(sources)
        .child(filters)
        .into_any_element()
}

/// One oscillator: switch, table and tuning, its wavetable, then its knobs.
fn oscillator(view: &View<'_>, osc: &str) -> AnyElement {
    let name = |part: &str| field(osc, part);
    let tuning = row()
        .child(lcd_cell(view, &name(OCTAVE), LABEL_OCTAVE))
        .child(lcd_cell(view, &name(SEMI), LABEL_SEMI))
        .child(lcd_cell(view, &name(FINE), LABEL_FINE));
    let info = div()
        .w(px(OSC_INFO_WIDTH))
        .flex()
        .flex_col()
        .gap(px(CELL_GAP))
        .child(choice_cell(view, &name(TABLE), TABLE_WIDTH))
        .child(tuning);
    let knobs = row()
        .child(lcd_cell(view, &name(UNISON), LABEL_UNISON))
        .child(knob_cell(view, &name(DETUNE), LABEL_DETUNE))
        .child(knob_cell(view, &name(BLEND), LABEL_BLEND))
        .child(knob_cell(view, &name(PHASE), LABEL_PHASE))
        .child(knob_cell(view, &name(RANDOM_PHASE), LABEL_RANDOM))
        .child(knob_cell(view, &name(PAN), LABEL_PAN))
        .child(knob_cell(view, &name(LEVEL), LABEL_LEVEL))
        .child(knob_cell(view, &name(POSITION), LABEL_POSITION))
        .child(labeled_choice(
            view,
            &name(WARP_MODE),
            LABEL_WARP,
            WARP_MODE_WIDTH,
        ))
        .child(knob_cell(view, &name(WARP), LABEL_WARP));
    let body = div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(info)
        .child(table_display(view, osc))
        .child(knobs);
    strip(view, &field(OSC_TITLE, osc), Some(&name(ON)), body).into_any_element()
}

/// The oscillator's table at its position, with neighbouring frames
/// stacked behind it.
fn table_display(view: &View<'_>, osc: &str) -> AnyElement {
    let table = view
        .param(&field(osc, TABLE))
        .map_or(0, |param| choice_index(param, view.value_of(param)));
    let position = view.value(&field(osc, POSITION)).unwrap_or_default();
    let frames = (0..=BACK_FRAMES)
        .rev()
        .map(|depth| {
            let at = position + depth as f64 / (BACK_FRAMES + 1) as f64;
            table_cycle(table, at.min(1.0), CYCLE_POINTS)
        })
        .collect();
    draw::wavetable(view.palette, frames, TABLE_DISPLAY)
}

fn sub(view: &View<'_>) -> gpui::Div {
    let name = |part: &str| field(SUB, part);
    let body = row()
        .items_center()
        .child(segments(view, &name(SHAPE), Some(&SUB_SHAPES)))
        .child(segments(view, &name(OCTAVE), None))
        .child(knob_cell(view, &name(PAN), LABEL_PAN))
        .child(knob_cell(view, &name(LEVEL), LABEL_LEVEL));
    strip(view, SUB_TITLE, Some(&name(ON)), body)
}

fn noise(view: &View<'_>) -> gpui::Div {
    let name = |part: &str| field(NOISE, part);
    let body = row()
        .child(knob_cell(view, &name(COLOR), LABEL_COLOR))
        .child(knob_cell(view, &name(PITCH), LABEL_PITCH))
        .child(knob_cell(view, &name(KEY_TRACK), LABEL_KEY))
        .child(knob_cell(view, &name(PAN), LABEL_PAN))
        .child(knob_cell(view, &name(LEVEL), LABEL_LEVEL));
    strip(view, NOISE_TITLE, Some(&name(ON)), body)
}

/// Filter `index`: type and source routing, its response, then its knobs.
fn filter_strip(view: &View<'_>, index: usize) -> AnyElement {
    let filter = &FILTERS[index % FILTERS.len()];
    let name = |part: &str| field(filter.prefix, part);
    let kind = view
        .param(&name(TYPE))
        .map_or(0, |param| choice_index(param, view.value_of(param)));
    let cutoff = view.value(&name(CUTOFF)).unwrap_or_default();
    let resonance = view.value(&name(RESONANCE)).unwrap_or_default();
    let routes = row().children(
        ROUTE_SOURCES
            .iter()
            .map(|(source, letter)| route_button(view, index, source, letter)),
    );
    let head = row()
        .items_center()
        .child(choice_cell(view, &name(TYPE), FILTER_TYPE_WIDTH))
        .child(routes);
    let knobs = row()
        .child(knob_cell(view, &name(CUTOFF), LABEL_CUTOFF))
        .child(knob_cell(view, &name(RESONANCE), LABEL_RESONANCE))
        .child(knob_cell(view, &name(PAN), LABEL_PAN))
        .child(knob_cell(view, &name(DRIVE), LABEL_DRIVE))
        .child(knob_cell(view, &name(FAT), LABEL_FAT))
        .child(knob_cell(view, &name(MIX), LABEL_MIX))
        .child(knob_cell(view, &name(KEY_TRACK), LABEL_KEY));
    let body = div()
        .flex()
        .flex_col()
        .gap(px(CELL_GAP))
        .child(head)
        .child(draw::curve(
            view.palette,
            filter_response(kind, cutoff, resonance, CURVE_POINTS),
            FILTER_DISPLAY,
        ))
        .child(knobs);
    strip(view, filter.title, Some(&name(ON)), body).into_any_element()
}

/// A letter that is lit while `source` feeds filter `filter`; clicking adds or
/// removes the filter from the source's route. Hidden while Prism has no
/// route for the source.
fn route_button(view: &View<'_>, filter: usize, source: &str, letter: &str) -> AnyElement {
    let Some(param) = view.param(&field(source, ROUTE)) else {
        return div().into_any_element();
    };
    let labels = choice_labels(param);
    let current = choice_index(param, view.value_of(param));
    let tags = FILTERS.map(|filter| filter.route);
    let tag = tags[filter % tags.len()];
    let active = labels
        .get(current)
        .is_some_and(|label| routes_to(label, tag));
    let next = toggled_route(&labels, current, tag, &tags);
    let (key, id, min) = (view.key, param.id, param.min);
    button(
        (ROUTE_ID, id.0 as usize * FILTERS.len() + filter),
        letter,
        active,
        ROUTE_WIDTH,
        view.theme,
    )
    .on_click(move |_, _, cx| {
        if let Some(next) = next {
            set(key, id, min + next as f64, cx);
        }
    })
    .into_any_element()
}
