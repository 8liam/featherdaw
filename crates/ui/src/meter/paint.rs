//! Stereo bars, level zones and peak marks.

use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};

use super::{config::*, types::Orientation};
use crate::ThemeColors;

/// What one frame of a meter shows, each a share of its length per side.
pub(super) struct Levels {
    pub peak: [f32; 2],
    pub rms: Option<[f32; 2]>,
    pub hold: [f32; 2],
}

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    orientation: Orientation,
    levels: Levels,
    colors: ThemeColors,
    window: &mut Window,
) {
    let vertical = orientation == Orientation::Vertical;
    let (thickness, length) = if vertical {
        (bounds.size.width, bounds.size.height)
    } else {
        (bounds.size.height, bounds.size.width)
    };
    let lane = ((thickness - px(GAP)) / 2.0).max(px(0.0));
    let Levels { peak, rms, hold } = levels;
    for (index, (level, hold)) in peak.into_iter().zip(hold).enumerate() {
        let rms = rms.map(|rms| rms[index]);
        let across = (lane + px(GAP)) * index as f32;
        let mut segment = |start: Pixels, end: Pixels, color: Hsla| {
            if end <= start {
                return;
            }
            let (origin, dimensions) = if vertical {
                (point(across, length - end), size(lane, end - start))
            } else {
                (point(start, across), size(end - start, lane))
            };
            // Keep adjacent warning and clipping bands flush.
            let radius = (lane / 2.0).min(px(2.0)).min((end - start) / 2.0);
            let low = if start == px(0.0) { radius } else { px(0.0) };
            let high = if end == length { radius } else { px(0.0) };
            let corners = if vertical {
                gpui::Corners {
                    top_left: high,
                    top_right: high,
                    bottom_left: low,
                    bottom_right: low,
                }
            } else {
                gpui::Corners {
                    top_left: low,
                    top_right: high,
                    bottom_left: low,
                    bottom_right: high,
                }
            };
            window.paint_quad(
                fill(Bounds::new(bounds.origin + origin, dimensions), color).corner_radii(corners),
            );
        };
        segment(px(0.0), length, colors.led_off);
        // With an RMS level, RMS is solid and only the part above it, up to
        // the peak, is dimmed, so no band is drawn twice.
        let (solid, dim) = match rms {
            Some(rms) => (rms.min(level), Some((rms.min(level), level))),
            None => (level, None),
        };
        let mut bands = |from: f32, to: f32, opacity: f32| {
            for (start, end, color) in [
                (0.0, WARNING_START, colors.meter_low),
                (WARNING_START, CLIP_START, colors.meter_mid),
                (CLIP_START, 1.0, colors.meter_high),
            ] {
                segment(
                    length * from.max(start),
                    length * to.min(end),
                    color.opacity(opacity),
                );
            }
        };
        bands(0.0, solid, 1.0);
        if let Some((from, to)) = dim {
            bands(from, to, PEAK_OVER_RMS_OPACITY);
        }
        if hold > 0.0 {
            let end = length * hold;
            let color = if hold >= CLIP_START {
                colors.meter_high
            } else {
                colors.text
            };
            segment((end - px(MARK)).max(px(0.0)), end, color);
        }
    }
}
