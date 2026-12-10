//! Tick and pixel mapping.

use std::ops::Range;

use studio_core::Tick;

use super::config::{INITIAL_SCALE, MAX_SCALE, MIN_SCALE};

#[derive(Debug, Clone, Copy)]
pub(super) struct Viewport {
    /// The tick at the left edge can be fractional after zooming or panning.
    pub(super) left: f64,
    pub(super) scale: f64,
    pub(super) scroll_y: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            left: 0.0,
            scale: INITIAL_SCALE,
            scroll_y: 0.0,
        }
    }
}

impl Viewport {
    pub(super) fn x(self, tick: Tick) -> f32 {
        self.x_at(tick.0 as f64)
    }

    /// `x` for a fractional tick.
    pub(super) fn x_at(self, tick: f64) -> f32 {
        ((tick - self.left) * self.scale) as f32
    }

    pub(super) fn at_x(self, x: f32) -> Tick {
        Tick((self.left + f64::from(x) / self.scale).floor() as u64)
    }

    pub(super) fn visible(self, width: f32) -> Range<Tick> {
        self.at_x(0.0)..self.at_x(width).saturating_add(Tick(1))
    }

    pub(super) fn zoom_at(&mut self, x: f32, scale: f64) {
        let x = f64::from(x.max(0.0));
        let anchor = self.left + x / self.scale;
        self.scale = scale.clamp(MIN_SCALE, MAX_SCALE);
        self.left = (anchor - x / self.scale).max(0.0);
    }

    pub(super) fn fit(&mut self, start: Tick, end: Tick, width: f32) {
        if end > start && width > 0.0 {
            self.scale = (f64::from(width) / (end.0 - start.0) as f64).clamp(MIN_SCALE, MAX_SCALE);
            self.left = start.0 as f64;
        }
    }

    pub(super) fn pan(&mut self, x: f32, y: f32, max_y: f32) {
        self.left = (self.left + f64::from(x) / self.scale).max(0.0);
        self.scroll_y = (self.scroll_y + y).clamp(0.0, max_y.max(0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_pixel_mapping_after_pan() {
        let mut view = Viewport {
            scale: 2.0,
            ..Viewport::default()
        };
        view.pan(40.0, 80.0, 50.0);
        assert_eq!(view.x(Tick(50)), 60.0);
        assert_eq!(view.at_x(view.x(Tick(50))), Tick(50));
        assert_eq!(view.visible(60.0), Tick(20)..Tick(51));
        assert_eq!(view.scroll_y, 50.0);
    }

    #[test]
    fn zoom_keeps_cursor_tick_and_limits_origin() {
        let mut view = Viewport {
            left: 100.0,
            scale: 1.0,
            ..Viewport::default()
        };
        view.zoom_at(48.0, 4.0);
        assert_eq!(view.at_x(48.0), Tick(148));
        view.zoom_at(48.0, MIN_SCALE);
        assert_eq!(view.left, 0.0);
        view.zoom_at(0.0, MAX_SCALE * 10.0);
        assert_eq!(view.scale, MAX_SCALE);
    }
}
