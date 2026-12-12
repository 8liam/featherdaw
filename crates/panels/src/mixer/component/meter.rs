//! Separately invalidated stereo track meters with a latched clip light.

use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};
use studio_core::{MixerTrackIndex, StereoPeak};
use studio_state::{AppState, EngineEvent};
use studio_ui::{ClipIndicator, Meter, format_db, labeled};

use crate::mixer::config::{CLIP_GAP, CLIP_LEVEL, CLIP_RESET_HINT, METER_LENGTH, PEAK_LABEL};
use crate::mixer::types::TrackMeter;

impl TrackMeter {
    pub(super) fn new(index: MixerTrackIndex, cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        let peak = engine.read(cx).state().meters[usize::from(index.0)];
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(event, EngineEvent::MetersUpdated) {
                let peak = engine.read(cx).state().meters[usize::from(this.index.0)];
                if this.observe(peak) {
                    cx.notify();
                }
            }
        })
        .detach();
        let mut meter = Self {
            index,
            peak: StereoPeak::default(),
            max_peak: 0.0,
            clipped: false,
        };
        meter.observe(peak);
        meter
    }

    /// Records a new reading. Returns whether anything shown changed.
    pub(crate) fn observe(&mut self, peak: StereoPeak) -> bool {
        let loudest = peak.left.max(peak.right);
        let clipped = self.clipped || loudest >= CLIP_LEVEL;
        let changed = peak != self.peak || clipped != self.clipped;
        self.peak = peak;
        self.clipped = clipped;
        if loudest.is_finite() {
            self.max_peak = self.max_peak.max(loudest);
        }
        changed
    }

    /// Follows another track, as the "C" strip does.
    pub(crate) fn set_index(&mut self, index: MixerTrackIndex, cx: &mut Context<Self>) {
        if self.index != index {
            self.index = index;
            self.peak = StereoPeak::default();
            self.reset();
            cx.notify();
        }
    }

    /// Clears the clip light and the highest level.
    pub(crate) fn reset(&mut self) {
        self.clipped = false;
        self.max_peak = 0.0;
    }
}

impl Render for TrackMeter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let length = px(METER_LENGTH);
        let tooltip = format!(
            "{} {CLIP_RESET_HINT}",
            labeled(PEAK_LABEL, &format_db(self.max_peak))
        );
        let meter = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(px(CLIP_GAP))
            .child(
                ClipIndicator::new("clip", self.clipped)
                    .tooltip(tooltip)
                    .on_reset(move |_, cx| {
                        let _ = meter.update(cx, |meter, cx| {
                            meter.reset();
                            cx.notify();
                        });
                    }),
            )
            .child(Meter::new("track-peak", self.peak).length(length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meter() -> TrackMeter {
        TrackMeter {
            index: MixerTrackIndex(1),
            peak: StereoPeak::default(),
            max_peak: 0.0,
            clipped: false,
        }
    }

    fn peak(left: f32, right: f32) -> StereoPeak {
        StereoPeak { left, right }
    }

    #[test]
    fn clip_latches_until_reset() {
        let mut meter = meter();
        assert!(meter.observe(peak(0.5, 0.2)));
        assert!(!meter.clipped);
        assert!(meter.observe(peak(0.3, 1.2)));
        assert!(meter.clipped);
        meter.observe(peak(0.1, 0.1));
        assert!(meter.clipped);
        assert_eq!(meter.max_peak, 1.2);
        meter.reset();
        assert!(!meter.clipped);
        assert_eq!(meter.max_peak, 0.0);
    }

    #[test]
    fn unchanged_readings_do_not_redraw() {
        let mut meter = meter();
        assert!(meter.observe(peak(0.5, 0.5)));
        assert!(!meter.observe(peak(0.5, 0.5)));
    }
}
