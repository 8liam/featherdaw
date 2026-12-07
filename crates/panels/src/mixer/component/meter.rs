//! Separately invalidated stereo track meters.

use gpui::{Context, IntoElement, Render, Window};
use studio_core::MixerTrackIndex;
use studio_state::{AppState, EngineEvent};
use studio_ui::{Meter, theme};

use crate::mixer::types::TrackMeter;

impl TrackMeter {
    pub(super) fn new(index: MixerTrackIndex, cx: &mut Context<Self>) -> Self {
        let engine = AppState::global(cx).engine.clone();
        let peak = engine.read(cx).state().meters[usize::from(index.0)];
        cx.subscribe(&engine, |this, engine, event, cx| {
            if matches!(event, EngineEvent::MetersUpdated) {
                let peak = engine.read(cx).state().meters[usize::from(this.index.0)];
                if peak != this.peak {
                    this.peak = peak;
                    cx.notify();
                }
            }
        })
        .detach();
        Self { index, peak }
    }
}

impl Render for TrackMeter {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Meter::new("track-peak", self.peak).length(theme(cx).sizes.fader_height)
    }
}
