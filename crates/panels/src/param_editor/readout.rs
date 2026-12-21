//! Live values a processor reports, such as the note a tuner hears. The
//! editor repaints on a timer while it shows one.

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, px};
use studio_plugin::builtin::note_name;
use studio_plugin::{GainMeter, GainReadout, PitchReading, Readout};
use studio_ui::ThemeColors;

use super::config::*;
use super::types::ParamEditor;

impl ParamEditor {
    /// The row that shows `readout`. Schedules the next repaint.
    pub(super) fn readout_row(
        &mut self,
        readout: Readout,
        colors: ThemeColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.refresh.is_none() {
            self.refresh = Some(cx.spawn(async |this, cx| {
                cx.background_executor().timer(READOUT_REFRESH).await;
                let _ = this.update(cx, |this, cx| {
                    this.refresh = None;
                    cx.notify();
                });
            }));
        }
        match readout {
            Readout::Pitch(reading) => pitch_row(reading, colors),
            Readout::Gain(gain) => gain_row(gain, colors),
        }
    }
}

/// The note, its cents and frequency, and a meter from -50 to +50 cents.
fn pitch_row(reading: Option<PitchReading>, colors: ThemeColors) -> AnyElement {
    let (note, detail) = reading.map_or_else(
        || (NO_PITCH.to_owned(), String::new()),
        |reading| {
            (
                note_name(reading.key),
                pitch_detail(reading.cents, reading.frequency),
            )
        },
    );
    let half = METER_WIDTH / 2.0;
    let marker = reading.map(|reading| {
        let cents = reading.cents.clamp(-METER_SPAN_CENTS, METER_SPAN_CENTS);
        let color = if cents.abs() <= IN_TUNE_CENTS {
            colors.accent
        } else {
            colors.text
        };
        div()
            .absolute()
            .top_0()
            .h_full()
            .w(px(METER_MARKER))
            .left(px(
                half + cents / METER_SPAN_CENTS * half - METER_MARKER / 2.0
            ))
            .bg(color)
    });
    let meter = div()
        .relative()
        .w(px(METER_WIDTH))
        .h(px(METER_HEIGHT))
        .rounded(px(SECTION_CORNER))
        .bg(colors.step_off)
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(METER_LINE))
                .left(px(half - METER_LINE / 2.0))
                .bg(colors.border),
        )
        .children(marker);
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
        .child(div().text_xl().text_color(colors.text).child(note))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(CONTROL_GAP))
                .child(meter)
                .child(div().text_xs().text_color(colors.text_muted).child(detail)),
        )
        .into_any_element()
}

/// Each gain meter: its name, a bar from the center (reduction left, boost
/// right) and its value. The playhead of a `GainReadout` is drawn on the
/// layout's curve instead.
fn gain_row(gain: GainReadout, colors: ThemeColors) -> AnyElement {
    let meters = gain
        .meters
        .into_iter()
        .flatten()
        .map(|meter| gain_meter(meter, colors));
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(SECTION_PADDING))
        .rounded(px(SECTION_CORNER))
        .bg(colors.panel)
        .border_1()
        .border_color(colors.border)
        .children(meters)
        .into_any_element()
}

fn gain_meter(meter: GainMeter, colors: ThemeColors) -> AnyElement {
    let half = GAIN_METER_WIDTH / 2.0;
    let share = (meter.db / GAIN_METER_SPAN_DB).clamp(-1.0, 1.0);
    let width = share.abs() * half;
    let fill = div()
        .absolute()
        .top_0()
        .h_full()
        .w(px(width))
        .left(px(if share < 0.0 { half - width } else { half }))
        .bg(colors.accent);
    let bar = div()
        .relative()
        .w(px(GAIN_METER_WIDTH))
        .h(px(METER_HEIGHT))
        .rounded(px(SECTION_CORNER))
        .bg(colors.step_off)
        .child(fill)
        .child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(px(METER_LINE))
                .left(px(half - METER_LINE / 2.0))
                .bg(colors.border),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(CONTROL_GAP))
        .child(div().text_xs().text_color(colors.text).child(meter.label))
        .child(bar)
        .child(
            div()
                .text_xs()
                .text_color(colors.text_muted)
                .child(gain_detail(meter.db)),
        )
        .into_any_element()
}
