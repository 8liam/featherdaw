//! Cuts a voice, or any phrase of separate notes, into syllables.

use super::config::{
    DEFAULT_SENSITIVITY, SYLLABLE_DIP_DB, SYLLABLE_FLOOR_DB, SYLLABLE_HOP_SECS,
    SYLLABLE_MIN_LENGTH_SECS, SYLLABLE_SENSITIVITY_DB, SYLLABLE_SNAP_SECS, SYLLABLE_WINDOW_SECS,
};
use super::detect::transient_frames;
use super::types::{OnsetSlicing, SliceSpan};
use crate::error::AnalysisError;
use crate::features::to_db;

/// Spans that sound like syllables, in order and without overlaps.
///
/// Method: a smoothed level curve finds the stretches louder than
/// `SYLLABLE_FLOOR_DB` under the peak, so pauses belong to no syllable. Each
/// stretch is then split where the level dips between two louder parts
/// (energy) and at the spectral-flux transients inside it, which catch a new
/// note or consonant sung without a dip. A span shorter than the shortest
/// syllable joins the one before it, or is dropped when it stands alone.
/// Held vowels stay whole. Fast rap and heavy reverb blur neighbouring
/// syllables together. Empty for silence.
pub fn syllable_spans(
    samples: &[f32],
    sample_rate: u32,
    slicing: OnsetSlicing,
) -> Result<Vec<SliceSpan>, AnalysisError> {
    let rate = f64::from(sample_rate);
    let hop = ((SYLLABLE_HOP_SECS * rate) as usize).max(1);
    let shortest = (slicing.min_length_secs.max(SYLLABLE_MIN_LENGTH_SECS) * rate) as usize;
    let snap = (SYLLABLE_SNAP_SECS * rate) as usize;
    let levels = level_curve(
        samples,
        hop,
        ((SYLLABLE_WINDOW_SECS * rate) as usize).max(hop),
    );
    let peak = levels.iter().copied().fold(f32::MIN, f32::max);
    if samples.iter().all(|sample| *sample == 0.0) || levels.is_empty() {
        return Ok(Vec::new());
    }
    let dip = SYLLABLE_DIP_DB
        + (DEFAULT_SENSITIVITY - slicing.sensitivity.clamp(0.0, 1.0)) * SYLLABLE_SENSITIVITY_DB;
    let transients = transient_frames(samples, sample_rate, slicing)?;
    let mut spans = Vec::new();
    for (first, last) in sounding_runs(&levels, peak - SYLLABLE_FLOOR_DB) {
        let start = snapped(first * hop, &transients, snap);
        let end = (last * hop).min(samples.len());
        let mut cuts: Vec<usize> = dips(&levels[first..last], dip)
            .into_iter()
            .map(|at| snapped((first + at) * hop, &transients, snap))
            .chain(transients.iter().copied())
            .filter(|at| *at > start && *at < end)
            .collect();
        cuts.sort_unstable();
        let mut from = start;
        for cut in cuts {
            // The tail after the last cut has to be a syllable too.
            if cut - from >= shortest && end - cut >= shortest {
                spans.push(span(from, cut));
                from = cut;
            }
        }
        if end.saturating_sub(from) >= shortest {
            spans.push(span(from, end));
        }
    }
    Ok(spans)
}

fn span(start: usize, end: usize) -> SliceSpan {
    SliceSpan {
        start: start as u64,
        end: end as u64,
    }
}

/// The transient nearest to `at` within `reach`, or `at`.
fn snapped(at: usize, transients: &[usize], reach: usize) -> usize {
    transients
        .iter()
        .copied()
        .filter(|transient| transient.abs_diff(at) <= reach)
        .min_by_key(|transient| transient.abs_diff(at))
        .unwrap_or(at)
}

/// Level in dB of `window` frames around every `hop`.
fn level_curve(samples: &[f32], hop: usize, window: usize) -> Vec<f32> {
    (0..samples.len().div_ceil(hop))
        .map(|index| {
            let centre = index * hop;
            let part = &samples
                [centre.saturating_sub(window / 2)..(centre + window / 2 + 1).min(samples.len())];
            let power = part.iter().map(|v| v * v).sum::<f32>() / part.len().max(1) as f32;
            to_db(power.sqrt())
        })
        .collect()
}

/// Index ranges of `levels` above `floor`.
fn sounding_runs(levels: &[f32], floor: f32) -> Vec<(usize, usize)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, level) in levels.iter().chain([&f32::MIN]).enumerate() {
        match (start, *level > floor) {
            (None, true) => start = Some(index),
            (Some(first), false) => {
                runs.push((first, index));
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// Indices of the lowest point between two parts that are both at least
/// `depth` dB louder than it.
fn dips(levels: &[f32], depth: f32) -> Vec<usize> {
    let mut found = Vec::new();
    let mut top = f32::MIN;
    let mut low: Option<(usize, f32)> = None;
    for (index, level) in levels.iter().copied().enumerate() {
        match low {
            // Climbed out of a dip deep enough on both sides.
            Some((at, bottom)) if top - bottom >= depth && level - bottom >= depth => {
                found.push(at);
                top = level;
                low = None;
            }
            _ if level > top => {
                top = level;
                low = None;
            }
            Some((_, bottom)) if level >= bottom => {}
            _ => low = Some((index, level)),
        }
    }
    found
}
