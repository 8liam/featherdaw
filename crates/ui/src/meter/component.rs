//! Meter rendering.

use std::time::Instant;

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    canvas, div,
};

use super::{
    config::*,
    paint::{Levels, paint},
    types::{Meter, Orientation},
};
use crate::theme::theme;

struct Hold {
    value: f32,
    until: Instant,
}

impl Hold {
    fn update(&mut self, level: f32, now: Instant, last: Instant) {
        if level >= self.value {
            self.value = level;
            self.until = now + std::time::Duration::from_secs_f32(HOLD_SECONDS);
        } else if now > self.until {
            let elapsed = now.duration_since(self.until.max(last)).as_secs_f32();
            self.value = (self.value - elapsed * FALL_PER_SECOND).max(level);
        }
    }
}

/// A linear level as a share of the meter length.
fn scale(level: f32) -> f32 {
    (1.0 - level.max(f32::MIN_POSITIVE).log10() * 20.0 / FLOOR_DB).clamp(0.0, 1.0)
}

impl RenderOnce for Meter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let length = self.length.unwrap_or(palette.sizes.fader_height);
        let (width, height) = match self.orientation {
            Orientation::Horizontal => (length, palette.sizes.meter_width),
            Orientation::Vertical => (palette.sizes.meter_width, length),
        };
        let now = Instant::now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| {
            (
                [
                    Hold {
                        value: 0.0,
                        until: now,
                    },
                    Hold {
                        value: 0.0,
                        until: now,
                    },
                ],
                now,
            )
        });
        let levels = [self.peak.left, self.peak.right].map(scale);
        let rms = self.rms.map(|rms| [rms.left, rms.right].map(scale));
        let holds = state.update(cx, |(holds, last), _| {
            for (hold, level) in holds.iter_mut().zip(levels) {
                hold.update(level, now, *last);
            }
            *last = now;
            [holds[0].value, holds[1].value]
        });
        div().id(self.id).w(width).h(height).child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    paint(
                        bounds,
                        self.orientation,
                        Levels {
                            peak: levels,
                            rms,
                            hold: holds,
                        },
                        palette.colors,
                        window,
                    );
                },
            )
            .size_full(),
        )
    }
}
