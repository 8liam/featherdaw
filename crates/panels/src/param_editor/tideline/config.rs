//! Labels, sizes and colors of Tideline's graph.

use gpui::{Hsla, hsla};
use studio_plugin::builtin::tideline_view::BANDS;

use crate::param_editor::config::{DIALOG_INSET, WIDE_WIDTH};

/// Graph size: the whole page across. Fixed, so a node's position is known
/// before layout.
pub(super) const GRAPH_WIDTH: f32 = WIDE_WIDTH - 2.0 * DIALOG_INSET;
pub(super) const GRAPH_HEIGHT: f32 = 270.0;
pub(super) const GRAPH_CORNER: f32 = 4.0;
/// Frequencies with a grid line, and the ones that are labelled.
pub(super) const FREQ_LINES: [(f64, Option<&str>); 10] = [
    (50.0, None),
    (100.0, Some("100")),
    (200.0, None),
    (500.0, None),
    (1_000.0, Some("1k")),
    (2_000.0, None),
    (5_000.0, None),
    (10_000.0, Some("10k")),
    (15_000.0, None),
    (30.0, None),
];
/// Gains with a grid line, in dB.
pub(super) const GAIN_LINES: [(f64, &str); 5] = [
    (18.0, "+18"),
    (9.0, "+9"),
    (0.0, "0"),
    (-9.0, "-9"),
    (-18.0, "-18"),
];
pub(super) const LABEL_INSET: f32 = 3.0;
pub(super) const LABEL_HEIGHT: f32 = 14.0;

/// Opacity of the spectrum before the EQ, and of the one after it.
pub(super) const BEFORE_ALPHA: f32 = 0.16;
pub(super) const AFTER_ALPHA: f32 = 0.55;
/// Opacity of the selected band's own curve, and of the resting curve while
/// the dynamics move the live one away from it.
pub(super) const BAND_ALPHA: f32 = 0.2;
pub(super) const RESTING_ALPHA: f32 = 0.45;
/// Opacity of a band that is switched off.
pub(super) const OFF_ALPHA: f32 = 0.3;
/// Opacity of the bar that shows how far a band may move.
pub(super) const RANGE_ALPHA: f32 = 0.35;

/// Nodes: diameter, the width of the range bar and the height of the live
/// marker on it.
pub(super) const NODE_SIZE: f32 = 18.0;
pub(super) const RANGE_WIDTH: f32 = 4.0;
pub(super) const MARKER_HEIGHT: f32 = 3.0;
pub(super) const MARKER_WIDTH: f32 = 14.0;
/// How far from a node's centre a press still grabs it.
pub(super) const GRAB_RADIUS: f32 = 13.0;
/// Octaves of Q a drag over the whole graph height covers, for shapes
/// without a gain.
pub(super) const DRAG_Q_OCTAVES: f64 = 8.0;
/// Octaves of Q one scroll step covers.
pub(super) const SCROLL_Q_OCTAVES: f64 = 0.125;

/// Band chips under the graph, with a gauge of the band's live gain.
pub(super) const CHIP_GAP: f32 = 4.0;
pub(super) const CHIP_WIDTH: f32 = (GRAPH_WIDTH - (BANDS - 1) as f32 * CHIP_GAP) / BANDS as f32;
pub(super) const CHIP_PADDING: f32 = 5.0;
pub(super) const GAUGE_HEIGHT: f32 = 4.0;
/// Gain change at either end of a gauge, in dB.
pub(super) const GAUGE_SPAN_DB: f32 = 24.0;
/// Gain changes smaller than this are not drawn, in dB.
pub(super) const MOVING_DB: f32 = 0.05;

pub(super) const GRAPH_ID: &str = "tideline-graph";
pub(super) const CHIP_ID: &str = "tideline-chip";
pub(super) const CHIP_LED_ID: &str = "tideline-on";
pub(super) const GRAPH_EDIT: &str = "Move EQ band";
pub(super) const GRAPH_HINT: &str = "Drag: frequency and gain. Scroll: Q. Double-click: reset gain. \
     Right-click: on or off.";
pub(super) const NO_MOVE: &str = "--";

/// Page of the layout with the global controls, and its section.
pub(super) const GLOBAL_PAGE: usize = 0;
pub(super) const GLOBAL_SECTION: usize = 1;

/// Every band has its own hue, from sea green round to coral.
pub(super) fn band_color(band: usize) -> Hsla {
    const FIRST_HUE: f32 = 0.42;
    const HUE_SPAN: f32 = 0.62;
    let hue = FIRST_HUE + HUE_SPAN * band as f32 / (BANDS - 1) as f32;
    hsla(hue.fract(), 0.62, 0.62, 1.0)
}

/// The hint while a band is dragged.
pub(super) fn drag_hint(band: usize, freq: &str, name: &str, value: &str) -> String {
    format!("Band {} {freq}, {name} {value}", band + 1)
}

/// Text of a live gain change.
pub(super) fn move_text(gain_db: f32) -> String {
    if gain_db.abs() < MOVING_DB {
        NO_MOVE.to_owned()
    } else {
        format!("{gain_db:+.1} dB")
    }
}
