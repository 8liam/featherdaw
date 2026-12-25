//! Placing one mark per period of the voice, always at the same point of
//! the cycle, so grains cut around the marks fit together at any spacing.

use super::config::{PERIOD_SEARCH, UNVOICED_SECONDS};
use super::detect::{hz_of, mono, runs};
use super::types::{PitchDoc, PitchTrack};
use crate::edit::AudioDoc;

/// The middle of one grain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mark {
    /// Source frame, with its fraction.
    pub(super) at: f64,
    /// Whether it marks a period of the voice.
    pub(super) voiced: bool,
}

/// Where the periods of a voice lie. They follow from the audio and its pitch
/// track alone, so one set serves every edit of the notes.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceMarks(pub(super) Vec<Mark>);

impl VoiceMarks {
    /// Finds the periods of the voice `doc` was detected in. Slow on a long
    /// file: run it off the UI thread.
    pub fn find(audio: &AudioDoc, doc: &PitchDoc) -> Self {
        Self(marks(&mono(audio), &doc.track))
    }
}

/// Marks from the first to the last frame: one per period where the track
/// has a pitch, evenly spaced elsewhere.
fn marks(samples: &[f32], track: &PitchTrack) -> Vec<Mark> {
    let spacing = f64::from(track.sample_rate) * UNVOICED_SECONDS;
    let mut marks = vec![Mark {
        at: 0.0,
        voiced: false,
    }];
    for run in runs(&track.pitch) {
        for at in periods(samples, track, run) {
            // Runs do not overlap, but the marks of two can come close.
            let last = marks.last().map_or(0.0, |mark| mark.at);
            if at <= last {
                continue;
            }
            if !marks.last().is_some_and(|mark| mark.voiced) || at - last > 2.0 * spacing {
                fill(&mut marks, at, spacing);
            }
            marks.push(Mark { at, voiced: true });
        }
    }
    let end = samples.len() as f64;
    fill(&mut marks, end, spacing);
    if marks.last().is_some_and(|mark| mark.at < end) {
        marks.push(Mark {
            at: end,
            voiced: false,
        });
    }
    marks
}

/// Evenly spaced unvoiced marks between the last mark and `until`.
fn fill(marks: &mut Vec<Mark>, until: f64, spacing: f64) {
    let from = marks.last().map_or(0.0, |mark| mark.at);
    let steps = ((until - from) / spacing).round().max(1.0) as usize;
    marks.extend((1..steps).map(|step| Mark {
        at: from + (until - from) * step as f64 / steps as f64,
        voiced: false,
    }));
}

/// The period marks of one run, in order. They start at the loudest peak
/// and follow the waveform both ways, each mark where the next cycle looks
/// most like the last.
fn periods(samples: &[f32], track: &PitchTrack, run: std::ops::Range<usize>) -> Vec<f64> {
    let hop = track.hop;
    let frames = run.start * hop..(run.end * hop).min(samples.len());
    let period = |at: f64| {
        let index = ((at / hop as f64).round() as usize).clamp(run.start, run.end - 1);
        track.pitch[index].map(|key| f64::from(track.sample_rate) / hz_of(f64::from(key)))
    };
    let Some(peak) = frames
        .clone()
        .max_by(|a, b| samples[*a].abs().total_cmp(&samples[*b].abs()))
    else {
        return Vec::new();
    };
    let walk = |direction: f64| {
        let mut found = Vec::new();
        let mut at = peak as f64;
        while let Some(length) = period(at) {
            let next = at + direction * step(samples, at, length, direction);
            if next < frames.start as f64 || next >= frames.end as f64 {
                break;
            }
            found.push(next);
            at = next;
        }
        found
    };
    let mut marks = walk(-1.0);
    marks.reverse();
    marks.push(peak as f64);
    marks.extend(walk(1.0));
    marks
}

/// The distance to the next cycle: the lag near `period` whose window looks
/// most like the one around `at`, to a fraction of a frame.
fn step(samples: &[f32], at: f64, period: f64, direction: f64) -> f64 {
    let half = (period / 2.0).round() as i64;
    let middle = at.round() as i64;
    let window = |middle: i64| {
        let start = usize::try_from(middle - half).ok()?;
        samples.get(start..start + 2 * half as usize)
    };
    let Some(here) = window(middle) else {
        return period;
    };
    let likeness = |lag: i64| {
        let there = window(middle + direction as i64 * lag)?;
        let (mut cross, mut energy) = (0.0_f64, f64::MIN_POSITIVE);
        for (a, b) in here.iter().zip(there) {
            cross += f64::from(*a) * f64::from(*b);
            energy += f64::from(*b) * f64::from(*b);
        }
        Some(cross / energy.sqrt())
    };
    let reach = (period * PERIOD_SEARCH).ceil() as i64;
    let nominal = period.round() as i64;
    let best = (nominal - reach..=nominal + reach)
        .filter_map(|lag| Some((lag, likeness(lag)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((lag, value)) = best else {
        return period;
    };
    let fraction = match (likeness(lag - 1), likeness(lag + 1)) {
        (Some(before), Some(after)) => {
            let curve = before - 2.0 * value + after;
            if curve < 0.0 {
                (0.5 * (before - after) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        }
        _ => 0.0,
    };
    lag as f64 + fraction
}
