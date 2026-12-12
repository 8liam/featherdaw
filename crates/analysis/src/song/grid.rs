//! Bars and sixteenth steps laid over the tracked beats.

use super::types::STEPS_PER_BAR;

/// One bar of the grid.
#[derive(Debug, Clone)]
pub(super) struct Bar {
    /// Start in seconds (its first beat).
    pub start: f64,
    /// End in seconds (the next bar's first beat).
    pub end: f64,
    /// Time of each sixteenth step.
    pub steps: [f64; STEPS_PER_BAR],
    /// Mean length of a sixteenth in seconds.
    pub step_secs: f64,
}

/// End of beat `index`: the next beat, or one period on for the last.
pub(super) fn beat_end(beats: &[f64], index: usize, period: f64) -> f64 {
    beats
        .get(index + 1)
        .copied()
        .or_else(|| beats.get(index).map(|t| t + period))
        .unwrap_or(0.0)
}

/// Whole bars of `beats_per_bar` beats from the first beat on. A trailing
/// partial bar is dropped.
pub(super) fn bars_from_beats(beats: &[f64], beats_per_bar: usize, period: f64) -> Vec<Bar> {
    let steps_per_beat = STEPS_PER_BAR / beats_per_bar.max(1);
    (0..beats.len() / beats_per_bar.max(1))
        .map(|bar| {
            let first = bar * beats_per_bar;
            let start = beats.get(first).copied().unwrap_or(0.0);
            let end = beat_end(beats, first + beats_per_bar - 1, period);
            let steps = std::array::from_fn(|step| {
                let beat = first + step / steps_per_beat;
                let begin = beats.get(beat).copied().unwrap_or(start);
                let length = beat_end(beats, beat, period) - begin;
                begin + length * (step % steps_per_beat) as f64 / steps_per_beat as f64
            });
            Bar {
                start,
                end,
                steps,
                step_secs: (end - start) / STEPS_PER_BAR as f64,
            }
        })
        .collect()
}
