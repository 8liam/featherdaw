//! Effect pictures: graphs drawn per style, and the live meter strip.

use gpui::{AnyElement, IntoElement, ParentElement as _, Styled as _, div, px};
use studio_core::StereoPeak;
use studio_plugin::GainReadout;
use studio_plugin::layout::{
    CurvePoints, GraphStyle, MeterSet, RESPONSE_MAX_HZ, RESPONSE_MIN_HZ, TRANSFER_FLOOR_DB,
    response_x,
};
use studio_plugin::visual::MeterReading;
use studio_ui::{
    BarOrigin, BarTone, CurveGrid, CurveStroke, CurveView, LevelBar, Meter, Orientation,
    ThemeColors, format_db,
};

use super::config::*;

/// Positions `step` apart from 0 to 1, without the edges.
fn even(step: f64) -> Vec<f32> {
    let count = (1.0 / step).round() as usize;
    (1..count).map(|line| (line as f64 * step) as f32).collect()
}

/// The guide lines of a graph of `style`.
pub(super) fn grid(style: GraphStyle) -> CurveGrid {
    match style {
        GraphStyle::Transfer => {
            let lines = even(TRANSFER_GRID_DB / -TRANSFER_FLOOR_DB);
            CurveGrid {
                vertical: lines.clone(),
                horizontal: lines,
                diagonal: true,
            }
        }
        GraphStyle::Response => {
            let mut decade = RESPONSE_MIN_HZ * DECADE;
            let mut vertical = Vec::new();
            while decade < RESPONSE_MAX_HZ {
                vertical.push(response_x(decade) as f32);
                decade *= DECADE;
            }
            CurveGrid {
                vertical,
                horizontal: even(GRAPH_QUARTER),
                diagonal: false,
            }
        }
        GraphStyle::Time | GraphStyle::Taps => CurveGrid {
            vertical: even(GRAPH_QUARTER),
            ..CurveGrid::default()
        },
        GraphStyle::Shape => CurveGrid {
            vertical: even(GRAPH_HALF),
            horizontal: even(GRAPH_HALF),
            diagonal: true,
        },
    }
}

/// Width and height of a graph of `style`. Graphs without a width stretch
/// across their section.
fn size(style: GraphStyle) -> (Option<f32>, f32) {
    match style {
        GraphStyle::Transfer | GraphStyle::Shape => (Some(GRAPH_SQUARE), GRAPH_SQUARE),
        GraphStyle::Response => (None, GRAPH_HEIGHT),
        GraphStyle::Time | GraphStyle::Taps => (None, GRAPH_TIME_HEIGHT),
    }
}

/// The curve's height at `x`, between its nearest points.
fn height_at(points: &[[f32; 2]], x: f32) -> Option<f32> {
    let after = points.iter().position(|point| point[0] >= x)?;
    let [x1, y1] = points[after];
    let Some(&[x0, y0]) = after.checked_sub(1).and_then(|before| points.get(before)) else {
        return Some(y1);
    };
    let span = x1 - x0;
    Some(if span > 0.0 {
        y0 + (y1 - y0) * (x - x0) / span
    } else {
        y1
    })
}

/// Where the live input level sits on a transfer curve, if above its floor.
fn transfer_marker(points: &[[f32; 2]], meters: Option<MeterReading>) -> Option<[f32; 2]> {
    let peak = meters?.input.into_iter().fold(0.0_f32, f32::max);
    let db = f64::from(DB_PER_DECADE * peak.max(f32::MIN_POSITIVE).log10());
    let x = ((db - TRANSFER_FLOOR_DB) / -TRANSFER_FLOOR_DB) as f32;
    (x > 0.0).then(|| {
        let x = x.min(1.0);
        [x, height_at(points, x).unwrap_or(x)]
    })
}

/// A graph of `points` drawn as `style`, grown to its cell's height when it
/// may `fill`.
pub(super) fn graph(
    points: CurvePoints,
    style: GraphStyle,
    meters: Option<MeterReading>,
    fill: bool,
    colors: ThemeColors,
) -> AnyElement {
    let marker = match style {
        GraphStyle::Transfer => transfer_marker(&points, meters),
        _ => None,
    };
    let stroke = match style {
        GraphStyle::Taps => CurveStroke::Segments,
        GraphStyle::Shape => CurveStroke::Line,
        _ => CurveStroke::Filled,
    };
    let (width, height) = size(style);
    let view = CurveView::new(points)
        .grid(grid(style))
        .stroke(stroke)
        .marker(marker)
        .colors(colors)
        .height(px(height));
    let view = if fill { view.fill_height() } else { view };
    match width {
        Some(width) => view.width(px(width)).into_any_element(),
        None => view.into_any_element(),
    }
}

/// One meter with its name over it and a reading under it.
fn cell(name: &str, meter: AnyElement, text: String, colors: ThemeColors) -> AnyElement {
    let caption = |text: String| {
        div()
            .text_xs()
            .text_color(colors.text_muted)
            .line_height(px(NAME_LINE))
            .whitespace_nowrap()
            .child(text)
    };
    div()
        .w(px(METER_CELL_WIDTH))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(METER_CELL_GAP))
        .child(caption(name.to_string()))
        .child(meter)
        .child(caption(text))
        .into_any_element()
}

/// The peak of a stereo pair, as text.
fn peak_text([left, right]: [f32; 2]) -> String {
    format_db(left.max(right))
}

/// The first `count` meters a processor names itself, one bar each from the
/// middle: down is gain taken away, up is gain added.
pub(super) fn gain_strip(
    count: usize,
    readout: Option<GainReadout>,
    colors: ThemeColors,
) -> AnyElement {
    let meters = readout
        .iter()
        .flat_map(|readout| readout.meters.iter().flatten())
        .take(count)
        .map(|meter| {
            let bar = LevelBar::new(meter.db / GAIN_METER_SPAN_DB)
                .origin(BarOrigin::Centre)
                .tone(if meter.db < 0.0 {
                    BarTone::Reduction
                } else {
                    BarTone::Level
                })
                .orientation(Orientation::Vertical)
                .length(px(METER_LENGTH))
                .thickness(px(METER_BAR_THICKNESS))
                .into_any_element();
            cell(meter.label, bar, gain_detail(meter.db), colors)
        });
    div()
        .flex()
        .items_start()
        .gap(px(CONTROL_GAP))
        .children(meters)
        .into_any_element()
}

/// The live meters `set` asks for, from `reading`.
pub(super) fn meter_strip(set: MeterSet, reading: MeterReading, colors: ThemeColors) -> AnyElement {
    let length = px(METER_LENGTH);
    let level = |id: &'static str, [left, right]: [f32; 2]| {
        Meter::new(id, StereoPeak { left, right })
            .orientation(Orientation::Vertical)
            .length(length)
            .into_any_element()
    };
    let mut column = Vec::new();
    if set.input {
        let meter = level(METER_IN_ID, reading.input);
        column.push(cell(METER_IN, meter, peak_text(reading.input), colors));
    }
    if set.reduction {
        let bar = LevelBar::new(reading.reduction_db / REDUCTION_RANGE_DB)
            .origin(BarOrigin::End)
            .tone(BarTone::Reduction)
            .orientation(Orientation::Vertical)
            .length(length)
            .thickness(px(METER_BAR_THICKNESS))
            .into_any_element();
        let text = format_db(10.0_f32.powf(-reading.reduction_db / DB_PER_DECADE));
        column.push(cell(METER_REDUCTION, bar, text, colors));
    }
    if set.output {
        let meter = level(METER_OUT_ID, reading.output);
        column.push(cell(METER_OUT, meter, peak_text(reading.output), colors));
    }
    let mut strip = div()
        .flex()
        .items_start()
        .gap(px(CONTROL_GAP))
        .children(column);
    if set.stereo {
        let row = |name: &str, bar: LevelBar, text: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(METER_CELL_GAP))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_xs()
                        .text_color(colors.text_muted)
                        .child(name.to_string())
                        .child(text),
                )
                .child(
                    bar.orientation(Orientation::Horizontal)
                        .length(px(STEREO_BAR_LENGTH))
                        .thickness(px(METER_BAR_THICKNESS)),
                )
        };
        let correlation = row(
            METER_CORRELATION,
            LevelBar::new(reading.correlation).origin(BarOrigin::Centre),
            format!("{:+.2}", reading.correlation),
        );
        let width = row(
            METER_STEREO_WIDTH,
            LevelBar::new(reading.width).tone(BarTone::Level),
            format!("{:.0}%", reading.width * PERCENT),
        );
        strip = strip.child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(CONTROL_GAP))
                .h(px(METER_STRIP_HEIGHT))
                .child(correlation)
                .child(width),
        );
    }
    strip.into_any_element()
}
