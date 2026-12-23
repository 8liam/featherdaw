//! Separately invalidated stereo track meters with a latched clip light.
//! Peak bars dim above the solid RMS level; a click on the meter or the clip
//! light resets the clip light, the highest level and the peak hold.

use std::rc::Rc;

use gpui::component::ElementExt as _;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use studio_core::{EngineState, MixerTrackIndex};
use studio_state::{AppState, EngineEvent};

use studio_ui::{ClipIndicator, ControlExt as _, Meter, TooltipExt as _, format_db, labeled};

use crate::mixer::config::{
    CLIP_GAP, CLIP_HEIGHT, CLIP_LEVEL, LUFS_HINT, LUFS_LABEL, LUFS_TITLE, METER_RESET_HINT,
    PEAK_LABEL, RMS_LABEL, format_lufs,
};
use crate::mixer::types::{LoudnessReadout, MeterReading, TrackMeter};

impl TrackMeter {
    pub(super) fn new(index: MixerTrackIndex, docked: bool, cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        let reading = MeterReading::of(engine.read(cx).state(), index);
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(event, EngineEvent::MetersUpdated) {
                let reading = MeterReading::of(engine.read(cx).state(), this.index);
                if this.observe(reading) && this.in_view.get() {
                    cx.notify();
                }
            }
        })
        .detach();
        let mut meter = Self {
            index,
            docked,
            reading: MeterReading::default(),
            max_peak: 0.0,
            clipped: false,
            resets: 0,
            in_view: Rc::default(),
            fader_stretch: px(0.0),
        };
        meter.observe(reading);
        meter
    }

    /// Records a new reading. Returns whether anything shown changed.
    pub(crate) fn observe(&mut self, reading: MeterReading) -> bool {
        let loudest = reading.peak.left.max(reading.peak.right);
        let clipped = self.clipped || loudest >= CLIP_LEVEL;
        let changed = reading != self.reading || clipped != self.clipped;
        self.reading = reading;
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
            self.reading = MeterReading::default();
            self.reset();
            cx.notify();
        }
    }

    /// Clears the clip light, the highest level and the peak hold.
    pub(crate) fn reset(&mut self) {
        self.clipped = false;
        self.max_peak = 0.0;
        self.resets = self.resets.wrapping_add(1);
    }

    /// Peak since the last reset, RMS and, on master, loudness.
    fn tooltip(&self) -> String {
        let rms = self.reading.rms.left.max(self.reading.rms.right);
        let mut text = format!(
            "{}\n{}",
            labeled(PEAK_LABEL, &format_db(self.max_peak)),
            labeled(RMS_LABEL, &format_db(rms)),
        );
        if self.index == MixerTrackIndex::MASTER {
            text.push('\n');
            text.push_str(&labeled(LUFS_LABEL, &format_lufs(self.reading.loudness)));
        }
        text.push('\n');
        text.push_str(METER_RESET_HINT);
        text
    }
}

impl MeterReading {
    /// What the engine shows for `index` now.
    pub(crate) fn of(state: &EngineState, index: MixerTrackIndex) -> Self {
        let track = usize::from(index.0);
        Self {
            peak: state.meters.get(track).copied().unwrap_or_default(),
            rms: state.rms.get(track).copied().unwrap_or_default(),
            loudness: (index == MixerTrackIndex::MASTER)
                .then_some(state.loudness)
                .flatten(),
        }
    }
}

impl Render for TrackMeter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = studio_ui::theme(cx);
        let colors = palette.colors;
        let length = palette.sizes.fader_height + self.fader_stretch - px(CLIP_HEIGHT + CLIP_GAP);
        let tooltip = SharedString::from(self.tooltip());
        let in_view = self.in_view.clone();
        let clip = cx.weak_entity();
        let bars = cx.weak_entity();
        div()
            .flex()
            .flex_col()
            .gap(px(CLIP_GAP))
            // Scrolling a strip moves the meter, which draws it again, so a
            // hidden meter needs no redraw until then.
            .on_prepaint(move |bounds, window, _| {
                let shown = window.content_mask().bounds.intersects(&bounds);
                in_view.set(shown || window.is_a11y_active());
            })
            .child(
                ClipIndicator::new("clip", self.clipped)
                    .tip(tooltip.clone())
                    .on_reset(move |_, cx| {
                        let _ = clip.update(cx, |meter, cx| {
                            meter.reset();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .id("meter-bars")
                    .cursor_pointer()
                    .tip(tooltip)
                    .control_when(self.docked, Role::Button, colors)
                    .on_click(move |_, _, cx| {
                        let _ = bars.update(cx, |meter, cx| {
                            meter.reset();
                            cx.notify();
                        });
                    })
                    .child(
                        Meter::new(("track-peak", self.resets), self.reading.peak)
                            .rms(self.reading.rms)
                            .length(length),
                    ),
            )
    }
}

impl LoudnessReadout {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        let text = format_lufs(engine.read(cx).state().loudness);
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(event, EngineEvent::MetersUpdated) {
                let text = format_lufs(engine.read(cx).state().loudness);
                // The engine moves loudness every 100 ms; redraw only when
                // the shown text changes.
                if text != this.text {
                    this.text = text;
                    cx.notify();
                }
            }
        })
        .detach();
        Self { text }
    }
}

impl Render for LoudnessReadout {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = studio_ui::theme(cx).colors;
        div()
            .id("master-loudness")
            .size_full()
            .px_1()
            .flex()
            .items_center()
            .justify_between()
            .text_xs()
            .tip(LUFS_HINT)
            .child(div().text_color(colors.text_muted).child(LUFS_TITLE))
            .child(self.text.clone())
    }
}

#[cfg(test)]
mod tests {
    use studio_core::StereoPeak;

    use super::*;
    use crate::mixer::types::Mixer;

    fn meter() -> TrackMeter {
        TrackMeter {
            index: MixerTrackIndex(1),
            docked: false,
            reading: MeterReading::default(),
            max_peak: 0.0,
            clipped: false,
            resets: 0,
            in_view: Rc::default(),
            fader_stretch: px(0.0),
        }
    }

    fn peak(left: f32, right: f32) -> MeterReading {
        MeterReading {
            peak: StereoPeak { left, right },
            ..MeterReading::default()
        }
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
        assert_eq!(meter.resets, 1);
    }

    #[test]
    fn an_rms_change_alone_redraws() {
        let mut meter = meter();
        assert!(meter.observe(peak(0.5, 0.5)));
        let mut reading = peak(0.5, 0.5);
        reading.rms = StereoPeak {
            left: 0.2,
            right: 0.2,
        };
        assert!(meter.observe(reading));
    }

    #[test]
    fn only_master_reads_loudness() {
        let state = EngineState {
            loudness: Some(-9.5),
            ..EngineState::default()
        };
        assert_eq!(
            MeterReading::of(&state, MixerTrackIndex::MASTER).loudness,
            Some(-9.5)
        );
        assert_eq!(MeterReading::of(&state, MixerTrackIndex(1)).loudness, None);
    }

    #[test]
    fn unchanged_readings_do_not_redraw() {
        let mut meter = meter();
        assert!(meter.observe(peak(0.5, 0.5)));
        assert!(!meter.observe(peak(0.5, 0.5)));
    }

    #[gpui::test]
    fn a_meter_scrolled_into_view_redraws_again(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            studio_utils::paths::isolate_config_dir();
            AppState::init_demo(cx);
        });
        let (mixer, cx) = cx.add_window_view(Mixer::new);
        cx.simulate_resize(gpui::size(px(900.0), px(700.0)));
        cx.run_until_parked();
        let last = cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            project.mixer.tracks.len() - 1
        });
        let in_view = |track: usize, cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| mixer.read(cx).meters[track].read(cx).in_view.get())
        };
        assert!(in_view(0, cx), "the docked master");
        assert!(in_view(1, cx), "the first insert");
        assert!(!in_view(last, cx), "the last insert");
        cx.update(|_, cx| {
            mixer.update(cx, |mixer, cx| {
                mixer.scroll.scroll_to_item(last - 1);
                cx.notify();
            });
        });
        cx.run_until_parked();
        assert!(in_view(last, cx), "the last insert after scrolling");
        assert!(!in_view(1, cx), "the first insert after scrolling");
    }
}
