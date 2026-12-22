//! Painting the waveform, the selection and the cursor.

use gpui::{Bounds, Hsla, Pixels, Window, fill, point, px, size};
use studio_core::WaveformPeaks;
use studio_media::config::MAX_OUTPUT_CHANNELS;
use studio_media::edit::FrameRange;
use studio_ui::Waveform;

use super::config::CURSOR_WIDTH;

/// The samples on screen, for views too close for the peaks.
pub(super) struct FineView {
    /// Frame of the first sample held, relative to the start of the view:
    /// one sample more on each side keeps the line whole at the edges.
    lead: usize,
    /// At most two channels, as the peaks.
    planes: Vec<Vec<f32>>,
}

impl FineView {
    pub(super) fn of(planes: &[Vec<f32>], start: usize, frames: usize) -> Self {
        let lead = usize::from(start > 0);
        let planes = planes
            .iter()
            .take(MAX_OUTPUT_CHANNELS)
            .map(|plane| {
                let end = (start + frames + 1).min(plane.len());
                plane.get(start - lead..end).unwrap_or(&[]).to_vec()
            })
            .collect();
        Self { lead, planes }
    }

    /// The lowest and highest value of the line through the samples between
    /// two positions in frames from the start of the view. `None` past the
    /// end of the audio.
    pub(super) fn range(&self, channel: usize, from: f64, to: f64) -> Option<(f32, f32)> {
        let plane = self.planes.get(channel)?;
        let last = plane.len().checked_sub(1)? as f64;
        let (from, to) = (from + self.lead as f64, to + self.lead as f64);
        if from > last {
            return None;
        }
        let to = to.min(last);
        let at = |position: f64| {
            let index = position as usize;
            let left = plane.get(index).copied().unwrap_or(0.0);
            let right = plane.get(index + 1).copied().unwrap_or(left);
            left + (right - left) * position.fract() as f32
        };
        let inside = plane
            .get(from.ceil() as usize..=to.floor() as usize)
            .unwrap_or(&[]);
        let ends = [at(from), at(to)];
        Some(
            inside
                .iter()
                .chain(&ends)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), sample| {
                    (low.min(*sample), high.max(*sample))
                }),
        )
    }

    fn paint(&self, frames: usize, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
        let width = f64::from(f32::from(bounds.size.width));
        if width <= 0.0 || self.planes.is_empty() {
            return;
        }
        let per_pixel = frames as f64 / width;
        let lane = bounds.size.height / self.planes.len() as f32;
        for column in 0..width.ceil() as usize {
            let from = column as f64 * per_pixel;
            for channel in 0..self.planes.len() {
                let Some((low, high)) = self.range(channel, from, from + per_pixel) else {
                    continue;
                };
                let (low, high) = (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0));
                let top = lane * (channel as f32 + (1.0 - high) / 2.0);
                let height = (lane * ((high - low) / 2.0)).max(px(CURSOR_WIDTH));
                window.paint_quad(fill(
                    Bounds::new(
                        bounds.origin + point(px(column as f32), top),
                        size(px(1.0), height),
                    ),
                    color,
                ));
            }
        }
    }
}

/// What one waveform paint needs.
pub(super) struct WavePaint {
    pub(super) peaks: Option<std::sync::Arc<WaveformPeaks>>,
    pub(super) fine: Option<FineView>,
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
        if let Some(fine) = &self.fine {
            fine.paint(self.view_frames, bounds, self.wave, window);
        } else if let Some(peaks) = &self.peaks {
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
