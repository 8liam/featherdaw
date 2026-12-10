//! Song time in seconds when tempo automation changes the tempo.

use crate::audio::RenderAutomation;
use crate::config::{PPQ, SECONDS_PER_MINUTE, TEMPO_MAP_STEP_TICKS};

use super::types::{Bpm, Tick};

/// Converts song ticks to seconds and back, following a tempo automation
/// lane the way the engine plays it: the base tempo before the first clip,
/// the envelope inside clips, and the last value held after a clip ends.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    base: Bpm,
    automation: Option<Automated>,
}

/// The automated stretch, sampled every `TEMPO_MAP_STEP_TICKS`.
#[derive(Debug, Clone, PartialEq)]
struct Automated {
    /// First automated tick.
    start: u64,
    /// Seconds at `start + i * TEMPO_MAP_STEP_TICKS`. Never empty.
    seconds: Vec<f64>,
    /// Tempo at each sample, for `tempo_at`.
    tempos: Vec<f64>,
    /// Tempo held after the last sample.
    end_tempo: f64,
}

fn seconds_per_tick(bpm: f64) -> f64 {
    SECONDS_PER_MINUTE / (bpm * f64::from(PPQ))
}

impl Default for TempoMap {
    fn default() -> Self {
        Self::constant(Bpm::default())
    }
}

impl TempoMap {
    /// A song that plays at one tempo throughout.
    pub fn constant(tempo: Bpm) -> Self {
        Self {
            base: tempo.clamped(),
            automation: None,
        }
    }

    /// A song at `base` tempo with an optional tempo automation lane, as
    /// compiled for the engine. Allocates; build it off the audio thread.
    pub fn new(base: Bpm, lane: Option<&RenderAutomation>) -> Self {
        let base = base.clamped();
        let Some((lane, first, last)) = lane
            .and_then(|lane| Some((lane, lane.spans.first()?.start.0, lane.spans.last()?.end.0)))
        else {
            return Self::constant(base);
        };
        let tempo = |tick: f64| {
            lane.value_at(tick)
                .map_or(base, |value| Bpm(value).clamped())
                .0
        };
        let step = TEMPO_MAP_STEP_TICKS;
        let samples = (last.saturating_sub(first)).div_ceil(step) as usize + 1;
        let mut seconds = Vec::with_capacity(samples);
        let mut tempos = Vec::with_capacity(samples);
        let mut elapsed = first as f64 * seconds_per_tick(base.0);
        for index in 0..samples {
            let tick = (first + index as u64 * step) as f64;
            seconds.push(elapsed);
            tempos.push(tempo(tick));
            // Midpoint rule over the next step.
            elapsed += step as f64 * seconds_per_tick(tempo(tick + step as f64 / 2.0));
        }
        Self {
            base,
            automation: Some(Automated {
                start: first,
                seconds,
                tempos,
                end_tempo: tempo(last as f64),
            }),
        }
    }

    /// Whether tempo automation changes the tempo anywhere.
    pub fn is_automated(&self) -> bool {
        self.automation.is_some()
    }

    /// The tempo before any automation.
    pub fn base(&self) -> Bpm {
        self.base
    }

    /// Seconds from the song start to `tick`. Does not allocate.
    pub fn seconds_at(&self, tick: f64) -> f64 {
        let tick = tick.max(0.0);
        let Some(automated) = &self.automation else {
            return tick * seconds_per_tick(self.base.0);
        };
        let start = automated.start as f64;
        if tick <= start {
            return tick * seconds_per_tick(self.base.0);
        }
        let step = TEMPO_MAP_STEP_TICKS as f64;
        let last = automated.seconds.len() - 1;
        let position = (tick - start) / step;
        let index = (position as usize).min(last);
        let inside = tick - (start + index as f64 * step);
        if index == last {
            return automated.seconds[last] + inside * seconds_per_tick(automated.end_tempo);
        }
        let from = automated.seconds[index];
        let to = automated.seconds[index + 1];
        from + (to - from) * inside / step
    }

    /// `seconds_at` for a whole tick.
    pub fn seconds_at_tick(&self, tick: Tick) -> f64 {
        self.seconds_at(tick.0 as f64)
    }

    /// The song position in ticks after `seconds`. Inverse of `seconds_at`.
    pub fn tick_at(&self, seconds: f64) -> f64 {
        let seconds = seconds.max(0.0);
        let base_ticks = seconds / seconds_per_tick(self.base.0);
        let Some(automated) = &self.automation else {
            return base_ticks;
        };
        let first = automated.seconds[0];
        if seconds <= first {
            return base_ticks;
        }
        let step = TEMPO_MAP_STEP_TICKS as f64;
        let last = automated.seconds.len() - 1;
        let after = automated.seconds.partition_point(|at| *at <= seconds);
        let index = after.saturating_sub(1).min(last);
        let start = automated.start as f64 + index as f64 * step;
        let from = automated.seconds[index];
        if index == last {
            return start + (seconds - from) / seconds_per_tick(automated.end_tempo);
        }
        let to = automated.seconds[index + 1];
        start + step * (seconds - from) / (to - from)
    }

    /// The tempo playing at `tick`.
    pub fn tempo_at(&self, tick: f64) -> Bpm {
        let Some(automated) = &self.automation else {
            return self.base;
        };
        let start = automated.start as f64;
        if tick < start {
            return self.base;
        }
        let index = ((tick - start) / TEMPO_MAP_STEP_TICKS as f64) as usize;
        Bpm(automated
            .tempos
            .get(index)
            .copied()
            .unwrap_or(automated.end_tempo))
    }
}
