//! Painting the waveform, the selection and the cursor.

use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};
use studio_core::WaveformPeaks;
use studio_media::edit::FrameRange;
use studio_ui::Waveform;

use super::config::CURSOR_WIDTH;

/// What one waveform paint needs.
pub(super) struct WavePaint {
    pub(super) peaks: Option<std::sync::Arc<WaveformPeaks>>,
    pub(super) view_start: usize,
    pub(super) view_frames: usize,
    pub(super) selection: Option<FrameRange>,
    pub(super) cursor: usize,
    pub(super) background: Hsla,
    pub(super) wave: Hsla,
    pub(super) selected: Hsla,
    pub(super) cursor_color: Hsla,
    pub(super) center: Hsla,
}

/// The x of `frame` inside `bounds`, for a view of `start` and `frames`.
pub(super) fn frame_x(frame: usize, start: usize, frames: usize, bounds: Bounds<Pixels>) -> Pixels {
    let width = f32::from(bounds.size.width);
    let offset = (frame as f64 - start as f64) / frames.max(1) as f64;
    bounds.origin.x + px((offset * f64::from(width)) as f32)
}

/// The frame under `x`, clamped to the audio.
pub(super) fn x_frame(
    x: Pixels,
    start: usize,
    frames: usize,
    total: usize,
    bounds: Bounds<Pixels>,
) -> usize {
    let width = f32::from(bounds.size.width).max(1.0);
    let offset = f32::from(x - bounds.origin.x) / width;
    let frame = start as f64 + f64::from(offset) * frames as f64;
    (frame.round().max(0.0) as usize).min(total)
}

impl WavePaint {
    pub(super) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        window.paint_quad(fill(bounds, self.background));
        let mid = bounds.origin.y + bounds.size.height / 2.0;
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.origin.x, mid),
                size(bounds.size.width, px(1.0)),
            ),
            self.center,
        ));
        let at = |frame| frame_x(frame, self.view_start, self.view_frames, bounds);
        if let Some(range) = self.selection {
            let left = at(range.start).max(bounds.origin.x);
            let right = at(range.end).min(bounds.origin.x + bounds.size.width);
            if right > left {
                window.paint_quad(fill(
                    Bounds::new(
                        point(left, bounds.origin.y),
                        size(right - left, bounds.size.height),
                    ),
                    self.selected,
                ));
            }
        }
        if let Some(peaks) = &self.peaks {
            let end = (self.view_start + self.view_frames).min(peaks.frames);
            Waveform::paint(peaks, self.view_start..end, bounds, self.wave, window);
        }
        let x = at(self.cursor);
        if x >= bounds.origin.x && x <= bounds.origin.x + bounds.size.width {
            window.paint_quad(fill(
                Bounds::new(
                    point(x, bounds.origin.y),
                    size(px(CURSOR_WIDTH), bounds.size.height),
                ),
                self.cursor_color,
            ));
        }
    }
}
