//! Shared min/max waveform painter.

use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};
use std::ops::Range;
use studio_core::{PeakLevel, WaveformPeaks};

use super::{config::MIN_MARK_HEIGHT, types::Waveform};

fn level_for_width(peaks: &WaveformPeaks, frames_per_pixel: f64) -> Option<&PeakLevel> {
    peaks
        .levels
        .iter()
        .filter(|level| level.frames_per_bin > 0)
        .take_while(|level| f64::from(level.frames_per_bin) <= frames_per_pixel)
        .last()
        .or_else(|| peaks.levels.iter().find(|level| level.frames_per_bin > 0))
}

impl Waveform {
    /// Paints a visible frame range from cached peak bins, including in editor canvases.
    pub fn paint(
        peaks: &WaveformPeaks,
        frames: Range<usize>,
        bounds: Bounds<Pixels>,
        color: Hsla,
        window: &mut Window,
    ) {
        let end = frames.end.min(peaks.frames);
        let start = frames.start.min(end);
        let width = f64::from(f32::from(bounds.size.width));
        if start == end || width <= 0.0 || bounds.size.height <= px(0.0) || peaks.channels == 0 {
            return;
        }
        let frames_per_pixel = (end - start) as f64 / width;
        let Some(level) = level_for_width(peaks, frames_per_pixel) else {
            return;
        };
        let bin_width = level.frames_per_bin as usize;
        let channels = usize::from(peaks.channels.min(2));
        let lane_height = bounds.size.height / channels as f32;
        for column in 0..width.ceil() as usize {
            let first = (start + (column as f64 * frames_per_pixel) as usize).min(end - 1);
            let after = start + ((column + 1) as f64 * frames_per_pixel).ceil() as usize;
            let last = after.min(end).max(first + 1) - 1;
            let bin_start = first / bin_width;
            let bin_end = (last / bin_width + 1).min(level.bins.len());
            let Some(bins) = level
                .bins
                .get(bin_start..bin_end)
                .filter(|bins| !bins.is_empty())
            else {
                continue;
            };
            for channel in 0..channels {
                let (minimum, maximum) =
                    bins.iter().fold((1.0_f32, -1.0_f32), |(min, max), bin| {
                        (min.min(bin[channel].min), max.max(bin[channel].max))
                    });
                let top = lane_height * (channel as f32 + (1.0 - maximum.clamp(-1.0, 1.0)) / 2.0);
                let height = (lane_height * ((maximum - minimum).clamp(0.0, 2.0) / 2.0))
                    .max(px(MIN_MARK_HEIGHT));
                let origin = bounds.origin + point(px(column as f32), top);
                let column_width = px(((width - column as f64).min(1.0)) as f32);
                window.paint_quad(fill(Bounds::new(origin, size(column_width, height)), color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_largest_bin_that_fits_and_uses_finest_when_zoomed_in() {
        let peaks = WaveformPeaks {
            frames: 2048,
            channels: 1,
            levels: [16, 64, 256]
                .into_iter()
                .map(|frames_per_bin| PeakLevel {
                    frames_per_bin,
                    bins: Vec::new(),
                })
                .collect(),
        };
        for (scale, bin) in [(1.0, 16), (63.0, 16), (64.0, 64), (1000.0, 256)] {
            assert_eq!(level_for_width(&peaks, scale).unwrap().frames_per_bin, bin);
        }
    }
}
