//! Splitting a pitch track into notes.
//!
//! Each voiced run is fitted with the staircase of whole semitones that
//! costs least: every frame pays its distance from the step it is on, and
//! every change of step pays a fixed price. Vibrato swings away and back too
//! quickly to be worth two changes, while a sung step pays for itself.

use super::config::{
    CENTER_TRIM, CHANGE_COST, KEY_MAX, MERGE_SECONDS, OCTAVE, OCTAVE_ERROR, OCTAVE_FIT, PULL_MAX,
    RELEASE_FADE, RELEASE_SECONDS,
};
use super::detect::{median, runs};
use super::types::{PitchNote, PitchTrack};

/// The notes of `track`. Octave errors inside a note are folded back into
/// the track.
pub(super) fn segment(track: &mut PitchTrack) -> Vec<PitchNote> {
    let hops_per_second = f64::from(track.sample_rate) / track.hop as f64;
    let change = (CHANGE_COST * hops_per_second) as f32;
    let shortest = (MERGE_SECONDS * hops_per_second).round() as usize;
    let release = (RELEASE_SECONDS * hops_per_second).round() as usize;
    let mut notes = Vec::new();
    for run in runs(&track.pitch) {
        let sung: Vec<f32> = track.pitch[run.clone()].iter().flatten().copied().collect();
        let parts = merge_short(steps(&sung, change), shortest);
        for part in join_release(parts, &sung, &track.level[run.clone()], release) {
            let hops = run.start + part.start..run.start + part.end;
            let center = center(&sung[part]);
            for pitch in track.pitch[hops.clone()].iter_mut().flatten() {
                fold(pitch, center);
            }
            let start = hops.start * track.hop;
            let end = (hops.end * track.hop).min(track.frames);
            notes.push(PitchNote::unedited(start, end, center));
        }
    }
    notes
}

/// The median of the middle of a note's pitches.
pub(super) fn center(pitch: &[f32]) -> f32 {
    let trim = (pitch.len() as f32 * CENTER_TRIM) as usize;
    median(&pitch[trim..pitch.len() - trim])
}

fn fold(pitch: &mut f32, center: f32) {
    let away = *pitch - center;
    let folded = *pitch - (OCTAVE as f32).copysign(away);
    if away.abs() > OCTAVE_ERROR && (folded - center).abs() < OCTAVE_FIT {
        *pitch = folded;
    }
}

/// The cheapest staircase through `pitch`, as the ranges of its steps.
fn steps(pitch: &[f32], change: f32) -> Vec<std::ops::Range<usize>> {
    let low = pitch.iter().copied().fold(KEY_MAX, f32::min).floor();
    let high = pitch.iter().copied().fold(0.0, f32::max).ceil();
    let states = (high - low).max(0.0) as usize + 1;
    let cost = |value: f32, state: usize| (value - low - state as f32).abs().min(PULL_MAX);
    let mut total = vec![0.0_f32; states];
    // For each frame and state, the state of the frame before.
    let mut from = Vec::with_capacity(pitch.len());
    for value in pitch {
        let (best, least) = least(&total);
        from.push(
            total
                .iter()
                .enumerate()
                .map(|(state, stay)| if *stay <= least + change { state } else { best })
                .collect::<Vec<usize>>(),
        );
        for (state, sum) in total.iter_mut().enumerate() {
            *sum = sum.min(least + change) + cost(*value, state) - least;
        }
    }
    let mut state = least(&total).0;
    let mut parts = Vec::new();
    let mut end = pitch.len();
    for index in (0..pitch.len()).rev() {
        let before = from[index][state];
        if before != state && index > 0 {
            parts.push(index..end);
            end = index;
        }
        state = before;
    }
    parts.push(0..end);
    parts.reverse();
    parts
}

fn least(costs: &[f32]) -> (usize, f32) {
    costs
        .iter()
        .copied()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0))
}

/// Joins steps shorter than `shortest` to the shorter of their neighbours.
fn merge_short(
    mut parts: Vec<std::ops::Range<usize>>,
    shortest: usize,
) -> Vec<std::ops::Range<usize>> {
    while parts.len() > 1 {
        let Some(short) = parts.iter().position(|part| part.len() < shortest) else {
            break;
        };
        let before = short.checked_sub(1).map(|at| parts[at].len());
        let after = parts.get(short + 1).map(ExactSizeIterator::len);
        let first = match (before, after) {
            (Some(before), Some(after)) if before <= after => short - 1,
            (Some(_), None) => short - 1,
            _ => short,
        };
        let joined = parts[first].start..parts[first + 1].end;
        parts.splice(first..=first + 1, [joined]);
    }
    parts
}

/// Joins the steps a voice makes while it fades out to the note they end.
/// `pitch` and `level` hold those of each frame.
fn join_release(
    mut parts: Vec<std::ops::Range<usize>>,
    pitch: &[f32],
    level: &[f32],
    longest: usize,
) -> Vec<std::ops::Range<usize>> {
    while let [.., before, last] = parts.as_mut_slice() {
        let heard = &level[last.clone()];
        let quarter = heard.len().div_ceil(4);
        let (first, end) = (&heard[..quarter], &heard[heard.len() - quarter..]);
        let sags = center(&pitch[last.clone()]) < center(&pitch[before.clone()]);
        let fades = median(end) < median(first) * RELEASE_FADE;
        if heard.len() > longest || !sags || !fades {
            break;
        }
        before.end = last.end;
        parts.pop();
    }
    parts
}
