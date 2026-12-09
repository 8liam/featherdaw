//! Synthesized metronome clicks.

use std::f32::consts::TAU;

use crate::config::{
    METRONOME_BAR_HZ, METRONOME_BEAT_HZ, METRONOME_CLICK_SECONDS, METRONOME_DECAY_SECONDS,
    METRONOME_LEVEL,
};

/// Two clicks built up front and a playback position.
pub(crate) struct Metronome {
    beat: Box<[f32]>,
    bar: Box<[f32]>,
    playing: Option<(bool, usize)>,
    pub(crate) enabled: bool,
}

fn synthesize(sample_rate: u32, hz: f32) -> Box<[f32]> {
    let frames = (f64::from(sample_rate) * METRONOME_CLICK_SECONDS) as usize;
    (0..frames)
        .map(|frame| {
            let seconds = frame as f32 / sample_rate as f32;
            let envelope = (-seconds / METRONOME_DECAY_SECONDS).exp();
            // Cosine, so the first frame is audible and marks the beat exactly.
            (seconds * hz * TAU).cos() * envelope * METRONOME_LEVEL
        })
        .collect()
}

impl Metronome {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            beat: synthesize(sample_rate, METRONOME_BEAT_HZ),
            bar: synthesize(sample_rate, METRONOME_BAR_HZ),
            playing: None,
            enabled: false,
        }
    }

    /// Starts a click if the metronome is on. `accent` marks the start of a bar.
    pub(crate) fn trigger(&mut self, accent: bool) {
        if self.enabled {
            self.trigger_count_in(accent);
        }
    }

    pub(crate) fn trigger_count_in(&mut self, accent: bool) {
        self.playing = Some((accent, 0));
    }

    pub(crate) fn silence(&mut self) {
        self.playing = None;
    }

    /// Adds the sounding click into a mono buffer.
    pub(crate) fn render(&mut self, out: &mut [f32]) {
        let Some((accent, position)) = self.playing else {
            return;
        };
        let click = if accent { &self.bar } else { &self.beat };
        let rest = click.get(position..).unwrap_or_default();
        for (sample, click) in out.iter_mut().zip(rest) {
            *sample += click;
        }
        let position = position + out.len();
        self.playing = (position < click.len()).then_some((accent, position));
    }
}
