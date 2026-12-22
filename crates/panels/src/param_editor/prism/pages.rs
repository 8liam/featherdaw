//! The MIX, FX, MATRIX and GLOBAL pages.

use gpui::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};

use super::config::*;
use super::widgets::*;

/// A fader, pan and route per source, the filters' mix, the unison spread
/// of each oscillator and the master level.
pub(super) fn mix(view: &View<'_>) -> AnyElement {
    let channel = |prefix: &str, title: String| {
        let body = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(CELL_GAP))
            .child(fader_cell(view, &field(prefix, LEVEL), LABEL_LEVEL))
            .child(knob_cell(view, &field(prefix, PAN), LABEL_PAN))
            .child(labeled_choice(
                view,
                &field(prefix, ROUTE),
                LABEL_ROUTE,
                MIX_STRIP_WIDTH - PADDING * 2.0,
            ));
        strip(view, &title, Some(&field(prefix, ON)), body).w(px(MIX_STRIP_WIDTH))
    };
    let oscillators = OSCILLATORS
        .iter()
        .map(|osc| channel(osc, field(OSC_TITLE, osc)));
    let filters = FILTERS.iter().map(|filter| {
        let (title, filter) = (filter.title, filter.prefix);
        let body = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(CELL_GAP))
            .child(fader_cell(view, &field(filter, MIX), LABEL_MIX))
            .child(knob_cell(view, &field(filter, PAN), LABEL_PAN));
        strip(view, title, Some(&field(filter, ON)), body).w(px(MIX_STRIP_WIDTH))
    });
    let master = strip(
        view,
        MASTER_TITLE,
        None,
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(CELL_GAP))
            .child(fader_cell(view, MASTER_LEVEL, LABEL_MASTER))
            .child(labeled_choice(
                view,
                FILTER_ROUTING,
                ROUTING_TITLE,
                MOD_CHOICE_WIDTH,
            )),
    );
    let unison = OSCILLATORS.iter().map(|osc| {
        let body = row()
            .child(knob_cell(view, &field(osc, SPREAD), LABEL_SPREAD))
            .child(knob_cell(view, &field(osc, DETUNE_RANGE), LABEL_RANGE))
            .child(labeled_choice(
                view,
                &field(osc, DETUNE_CURVE),
                LABEL_CURVE,
                MOD_CHOICE_WIDTH,
            ));
        strip(view, &field(UNISON_TITLE, osc), Some(&field(osc, ON)), body)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(
            div()
                .flex()
                .gap(px(GAP))
                .children(oscillators)
                .child(channel(SUB, SUB_TITLE.to_owned()))
                .child(channel(NOISE, NOISE_TITLE.to_owned()))
                .children(filters)
                .child(master),
        )
        // Its own id: the unison strips repeat the oscillator switches.
        .child(div().id(UNISON_ROW_ID).flex().gap(px(GAP)).children(unison))
        .into_any_element()
}

/// The effect rack: every effect with its switch and knobs.
pub(super) fn fx(view: &View<'_>) -> AnyElement {
    let modules: Vec<AnyElement> = EFFECTS
        .iter()
        .map(|(effect, fields)| {
            let body = row().flex_wrap().children(
                fields
                    .iter()
                    .map(|part| control(view, &field(effect, part), part)),
            );
            strip(view, effect, Some(&field(effect, ON)), body)
                .w(px(FX_WIDTH))
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_wrap()
        .gap(px(GAP))
        .children(modules)
        .into_any_element()
}

/// The modulation matrix: one row per slot.
pub(super) fn matrix(view: &View<'_>) -> AnyElement {
    let widths = [
        MATRIX_INDEX_WIDTH,
        MATRIX_CHOICE_WIDTH,
        MATRIX_CHOICE_WIDTH,
        MATRIX_SMALL_WIDTH,
        MATRIX_CHOICE_WIDTH,
        MATRIX_SMALL_WIDTH,
        MATRIX_SMALL_WIDTH,
    ];
    let header = row().children(
        MATRIX_HEADER
            .iter()
            .zip(widths)
            .map(|(title, width)| caption(view.palette, *title).w(px(width))),
    );
    let rows = (0..MOD_ROWS).map(|index| {
        let prefix = mod_prefix(index);
        let name = |part: &str| field(&prefix, part);
        let present = view.param(&name(MOD_SOURCE)).is_some();
        row()
            .items_center()
            .h(px(MATRIX_ROW_HEIGHT))
            .opacity(if present { 1.0 } else { MISSING_OPACITY })
            .child(caption(view.palette, (index + 1).to_string()).w(px(MATRIX_INDEX_WIDTH)))
            .child(choice_cell(view, &name(MOD_SOURCE), MATRIX_CHOICE_WIDTH))
            .child(choice_cell(view, &name(MOD_AUX), MATRIX_CHOICE_WIDTH))
            .child(
                div()
                    .w(px(MATRIX_SMALL_WIDTH))
                    .child(lcd_only(view, &name(MOD_AMOUNT))),
            )
            .child(choice_cell(
                view,
                &name(MOD_DESTINATION),
                MATRIX_CHOICE_WIDTH,
            ))
            .child(
                div()
                    .w(px(MATRIX_SMALL_WIDTH))
                    .child(compact(view, &name(MOD_CURVE))),
            )
            .child(
                div()
                    .w(px(MATRIX_SMALL_WIDTH))
                    .child(switch(view, &name(MOD_BIPOLAR), "")),
            )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .p(px(PADDING))
        .rounded(px(CORNER))
        .bg(view.palette.strip)
        .border_1()
        .border_color(view.palette.border)
        .child(header)
        .children(rows)
        .into_any_element()
}

/// A matrix cell that suits the parameter: a dropdown or an LCD.
fn compact(view: &View<'_>, name: &str) -> AnyElement {
    match view.param(name).map(|param| &param.kind) {
        Some(studio_plugin::ParamKind::Choice { .. }) => {
            choice_cell(view, name, MATRIX_SMALL_WIDTH)
        }
        _ => lcd_only(view, name),
    }
}

/// Tuning, velocity, voices, the pitch envelope and the wavetable files.
pub(super) fn global(view: &View<'_>, files: Option<AnyElement>) -> AnyElement {
    let tuning = strip(
        view,
        TUNING_TITLE,
        None,
        row()
            .child(knob_cell(view, MASTER_TUNE, LABEL_TUNE))
            .child(knob_cell(view, VELOCITY, LABEL_VELOCITY))
            .child(lcd_cell(view, POLYPHONY, LABEL_VOICES))
            .child(knob_cell(view, MASTER_LEVEL, LABEL_MASTER)),
    );
    let pitch = strip(
        view,
        PITCH_ENV_TITLE,
        None,
        row().children(
            PITCH_ENV
                .iter()
                .map(|(name, label)| control(view, name, label)),
        ),
    );
    let files = files.map(|files| strip(view, FILES_TITLE, None, files));
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(div().flex().gap(px(GAP)).child(tuning).child(pitch))
        .children(files)
        .into_any_element()
}
