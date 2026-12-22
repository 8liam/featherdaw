//! The bottom of the OSC page: macros, the tabbed modulation sources
//! (envelopes, LFOs, velocity and note) and the voicing box.

use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_plugin::builtin::prism_preview::{EnvelopeShape, envelope_curve, lfo_curve};

use super::SourceTab;
use super::config::*;
use super::draw;
use super::lookup::choice_index;
use super::widgets::*;
use crate::param_editor::types::ParamEditor;

/// Every source tab, in strip order.
fn tabs() -> Vec<(SourceTab, String)> {
    let envelopes =
        (0..ENVELOPES.len()).map(|index| (SourceTab::Env(index), source_label(ENV_TAB, index)));
    let lfos = (0..LFOS).map(|index| (SourceTab::Lfo(index), source_label(LFO_TAB, index)));
    envelopes
        .chain(lfos)
        .chain([
            (SourceTab::Velo, VELO_TAB.to_owned()),
            (SourceTab::Note, NOTE_TAB.to_owned()),
        ])
        .collect()
}

pub(super) fn bottom(
    view: &View<'_>,
    selected: SourceTab,
    cx: &mut Context<ParamEditor>,
) -> AnyElement {
    div()
        .flex()
        .gap(px(GAP))
        .child(macros(view))
        .child(sources(view, selected, cx))
        .child(voicing(view))
        .into_any_element()
}

fn macros(view: &View<'_>) -> AnyElement {
    let names: Vec<String> = (0..MACROS).map(macro_name).collect();
    let rows = names
        .chunks(MACRO_COLUMNS)
        .map(|pair| row().children(pair.iter().map(|name| knob_cell(view, name, name.as_str()))));
    strip(
        view,
        MACROS_TITLE,
        None,
        div().flex().flex_col().gap(px(CELL_GAP)).children(rows),
    )
    .into_any_element()
}

fn sources(view: &View<'_>, selected: SourceTab, cx: &mut Context<ParamEditor>) -> AnyElement {
    let strip_tabs = row()
        .gap(px(1.0))
        .children(tabs().into_iter().enumerate().map(|(index, (tab, label))| {
            button(
                (SOURCE_TAB_ID, index),
                &label,
                tab == selected,
                SOURCE_TAB_WIDTH,
                view.theme,
            )
            .h(px(TAB_HEIGHT))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.prism.source = tab;
                cx.notify();
            }))
        }));
    let body = match selected {
        SourceTab::Env(index) => envelope(view, ENVELOPES.get(index).copied().unwrap_or_default()),
        SourceTab::Lfo(index) => lfo(view, &lfo_prefix(index)),
        SourceTab::Velo => row()
            .child(caption(view.palette, VELOCITY_TITLE))
            .child(knob_cell(view, VELOCITY, LABEL_VELOCITY))
            .into_any_element(),
        SourceTab::Note => row()
            .child(caption(view.palette, NOTE_TITLE))
            .children(
                FILTERS
                    .iter()
                    .map(|filter| knob_cell(view, &field(filter.prefix, KEY_TRACK), filter.prefix)),
            )
            .child(knob_cell(view, &field(NOISE, KEY_TRACK), NOISE_TITLE))
            .into_any_element(),
    };
    // Its own id: the NOTE tab repeats knobs the filter strips show.
    div()
        .id(SOURCE_BODY_ID)
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(CELL_GAP))
        .p(px(PADDING))
        .rounded(px(CORNER))
        .bg(view.palette.strip)
        .border_1()
        .border_color(view.palette.border)
        .child(strip_tabs)
        .child(body)
        .into_any_element()
}

/// The envelope's graph, its stage knobs and, once Prism has them, its
/// stage curves.
fn envelope(view: &View<'_>, prefix: &str) -> AnyElement {
    let time = |stage: &str| view.value(&field(prefix, stage)).unwrap_or_default();
    let [attack, hold, decay, sustain, release] = ENVELOPE_STAGES.map(|(stage, _)| time(stage));
    let graph = draw::curve(
        view.palette,
        envelope_curve(EnvelopeShape {
            attack,
            hold,
            decay,
            sustain,
            release,
        }),
        SOURCE_DISPLAY,
    );
    let stages = row().children(
        ENVELOPE_STAGES
            .iter()
            .map(|(stage, label)| knob_cell(view, &field(prefix, stage), label)),
    );
    let curves = row().children(
        ENVELOPE_CURVES
            .iter()
            .map(|(stage, label)| knob_cell(view, &field(prefix, stage), label)),
    );
    row()
        .gap(px(GAP))
        .child(graph)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(CELL_GAP))
                .child(stages)
                .child(curves),
        )
        .into_any_element()
}

/// The LFO's shape, its mode and rate, and its timing knobs.
fn lfo(view: &View<'_>, prefix: &str) -> AnyElement {
    let name = |part: &str| field(prefix, part);
    let shape = view
        .param(&name(SHAPE))
        .map_or(0, |param| choice_index(param, view.value_of(param)));
    let graph = draw::curve(view.palette, lfo_curve(shape, CURVE_POINTS), SOURCE_DISPLAY);
    let rate = row()
        .items_center()
        .child(choice_cell(view, &name(SHAPE), MOD_CHOICE_WIDTH))
        .child(segments(view, &name(LFO_MODE), None))
        .child(switch(view, &name(LFO_RETRIGGER), LABEL_RETRIGGER));
    let timing = row()
        .child(knob_cell(view, &name(LFO_RATE), LABEL_RATE))
        .child(
            div()
                .pt(px(CELL_GAP))
                .child(switch(view, &name(LFO_SYNC), LABEL_SYNC)),
        )
        .child(labeled_choice(
            view,
            &name(LFO_DIVISION),
            LFO_DIVISION,
            DIVISION_WIDTH,
        ))
        .children(
            LFO_KNOBS
                .iter()
                .map(|(part, label)| knob_cell(view, &name(part), label)),
        );
    let body = row().gap(px(GAP)).child(graph).child(
        div()
            .flex()
            .flex_col()
            .gap(px(CELL_GAP))
            .child(rate)
            .child(timing),
    );
    let present = view.param(&name(SHAPE)).is_some();
    body.opacity(if present { 1.0 } else { MISSING_OPACITY })
        .into_any_element()
}

fn voicing(view: &View<'_>) -> AnyElement {
    let body = div()
        .flex()
        .flex_col()
        .gap(px(CELL_GAP))
        .child(segments(view, VOICE_MODE, None))
        .child(
            row()
                .items_center()
                .child(switch(view, LEGATO, LABEL_LEGATO))
                .child(switch(view, ALWAYS_GLIDE, LABEL_ALWAYS)),
        )
        .child(
            row()
                .child(lcd_cell(view, POLYPHONY, LABEL_POLY))
                .child(knob_cell(view, GLIDE, LABEL_PORTA))
                .child(knob_cell(view, GLIDE_CURVE, LABEL_CURVE)),
        );
    strip(view, VOICING_TITLE, None, body)
        .w(px(VOICING_WIDTH))
        .into_any_element()
}
