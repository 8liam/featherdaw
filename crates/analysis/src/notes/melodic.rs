//! One voice to notes, on the pitch editor's detector.

use std::ops::Range;

use studio_core::{HeardBend, HeardNote, MIDI_KEY_MAX};
use studio_media::edit::AudioDoc;
use studio_media::pitch::{PitchTrack, detect};

use super::config::{BEND_MIN_SEMITONES, EDGE_LEVEL, EDGE_PEAK_SECS, EDGE_REACH_SECS};
use super::level::{check, rises, rms, velocity};
use super::types::MelodicOptions;
use crate::error::AnalysisError;
use crate::slices::{OnsetSlicing, transient_frames};

/// The notes of one voice, in order and without overlaps.
///
/// Method: the pitch editor's detector follows the pitch every 5 ms and fits
/// a staircase of semitones to it, so vibrato and scoops stay inside a note.
/// A note that starts or ends in silence is then moved to where the sound
/// does, and a note struck again on the same pitch is split at the attack.
/// It hears 60 to 1400 Hz and one voice at a time.
pub fn melodic_notes(
    samples: &[f32],
    sample_rate: u32,
    options: MelodicOptions,
) -> Result<Vec<HeardNote>, AnalysisError> {
    check(samples, sample_rate)?;
    let frames = |seconds: f64| (seconds * f64::from(sample_rate)).round() as usize;
    let shortest = frames(options.min_note_secs).max(1);
    let doc = detect(&AudioDoc {
        sample_rate,
        planes: vec![samples.to_vec()],
    });
    let mut attacks = transient_frames(samples, sample_rate, OnsetSlicing::default())?;
    attacks.retain(|at| rises(samples, sample_rate, *at));
    let (reach, peak_span) = (frames(EDGE_REACH_SECS), frames(EDGE_PEAK_SECS));
    let mut parts: Vec<(Range<usize>, u8)> = Vec::new();
    for (index, note) in doc.notes.iter().enumerate() {
        let before = index.checked_sub(1).map_or(0, |last| doc.notes[last].end);
        let after = doc
            .notes
            .get(index + 1)
            .map_or(samples.len(), |next| next.start);
        // Edges shared with another note are pitch changes, not silence.
        let start = if before < note.start || index == 0 {
            sound_start(samples, note.start, before, reach, peak_span)
        } else {
            nearest(&attacks, note.start, reach)
        };
        let end = if after > note.end {
            sound_end(samples, note.end, after, reach, peak_span)
        } else {
            nearest(&attacks, note.end, reach)
        };
        let key = note.center.round().clamp(0.0, f32::from(MIDI_KEY_MAX)) as u8;
        let mut from = start;
        for cut in attacks.iter().copied() {
            if cut >= from + shortest && cut + shortest <= end {
                parts.push((from..cut, key));
                from = cut;
            }
        }
        if end >= from + shortest {
            parts.push((from..end, key));
        }
    }
    let levels: Vec<f32> = parts
        .iter()
        .map(|(range, _)| rms(samples, range.clone()))
        .collect();
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    Ok(parts
        .into_iter()
        .zip(levels)
        .map(|((range, key), level)| HeardNote {
            start: range.start,
            end: range.end,
            key,
            velocity: velocity(level, loudest),
            bend: if options.bends {
                bend(&doc.track, range, key)
            } else {
                Vec::new()
            },
        })
        .collect())
}

/// The attack nearest to `at` within `reach`, or `at`.
fn nearest(attacks: &[usize], at: usize, reach: usize) -> usize {
    attacks
        .iter()
        .copied()
        .filter(|attack| attack.abs_diff(at) <= reach)
        .min_by_key(|attack| attack.abs_diff(at))
        .unwrap_or(at)
}

fn peak(part: &[f32]) -> f32 {
    part.iter().fold(0.0, |top, v| top.max(v.abs()))
}

/// Where the sound around the detected start `at` begins, no earlier than
/// `floor`. A start over a sound that is still ringing stays.
fn sound_start(samples: &[f32], at: usize, floor: usize, reach: usize, span: usize) -> usize {
    let first = at.saturating_sub(reach).max(floor);
    let level = EDGE_LEVEL * peak(&samples[at..(at + span).min(samples.len())]);
    let last = (at + reach).min(samples.len());
    match samples[first..last].iter().position(|v| v.abs() >= level) {
        Some(0) if first > 0 => at,
        Some(offset) => first + offset,
        None => at,
    }
}

/// Where the sound around the detected end `at` stops, no later than `limit`.
fn sound_end(samples: &[f32], at: usize, limit: usize, reach: usize, span: usize) -> usize {
    let last = (at + reach).min(limit).min(samples.len());
    let first = at.saturating_sub(reach);
    let level = EDGE_LEVEL * peak(&samples[at.saturating_sub(span)..at]);
    match samples[first..last].iter().rposition(|v| v.abs() >= level) {
        Some(offset) if first + offset + 1 < last || last == samples.len() => first + offset + 1,
        _ => at,
    }
}

/// The pitch inside `range` in semitones from `key`; empty when it stays on
/// the key.
fn bend(track: &PitchTrack, range: Range<usize>, key: u8) -> Vec<HeardBend> {
    let points: Vec<HeardBend> = track
        .pitch
        .iter()
        .enumerate()
        .map(|(hop, pitch)| (hop * track.hop, pitch))
        .filter(|(frame, _)| range.contains(frame))
        .filter_map(|(frame, pitch)| {
            pitch.map(|pitch| HeardBend {
                frame,
                semitones: pitch - f32::from(key),
            })
        })
        .collect();
    if points
        .iter()
        .all(|point| point.semitones.abs() < BEND_MIN_SEMITONES)
    {
        return Vec::new();
    }
    points
}
