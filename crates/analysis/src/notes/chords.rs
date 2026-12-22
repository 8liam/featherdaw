//! Chords to notes, by the strongest pitches of each onset.

use studio_core::HeardNote;

use super::config::{
    CHORD_FRAME_SECS, CHORD_HARMONIC_FIT, CHORD_HARMONIC_SHARE, CHORD_HARMONICS,
    CHORD_HOP_FRACTION, CHORD_KEYS, CHORD_NOTE_FLOOR, CHORD_PEAK_FLOOR, EDGE_REACH_SECS,
};
use super::level::{check, rises, velocity};
use super::types::ChordOptions;
use crate::config::{A4_HZ, A4_MIDI, EPSILON, SEMITONES};
use crate::error::AnalysisError;
use crate::features::{FrameLayout, for_each_frame, onset_analysis};
use crate::slices::{OnsetSlicing, syllable_spans};

/// A partial of a spectrum: its MIDI key with fraction, and its level.
#[derive(Debug, Clone, Copy)]
struct Partial {
    key: f32,
    level: f32,
}

/// The notes of each chord, in order of start, then strongest first.
///
/// Method: the audio is cut at onsets and pauses, then the averaged spectrum
/// of each part gives its partials. The partial whose harmonics add up to
/// the most is a note; its harmonics are taken out and the search repeats,
/// up to `voices` times. Doubled octaves are often heard as one note, and
/// drums or dense mixes give wrong ones.
pub fn chord_notes(
    samples: &[f32],
    sample_rate: u32,
    options: ChordOptions,
) -> Result<Vec<HeardNote>, AnalysisError> {
    check(samples, sample_rate)?;
    let slicing = OnsetSlicing {
        sensitivity: options.sensitivity,
        min_length_secs: options.min_note_secs,
    };
    let onsets = onset_analysis(samples, sample_rate)?.onset_times;
    let rate = f64::from(sample_rate);
    // A chord that swells in has no sharp rise to place it by, so the
    // spectral change does.
    let placed = |at: u64| {
        let at = at as usize;
        if rises(samples, sample_rate, at) {
            return at;
        }
        onsets
            .iter()
            .map(|time| (f64::from(*time) * rate) as usize)
            .filter(|onset| onset.abs_diff(at) as f64 <= EDGE_REACH_SECS * rate)
            .min_by_key(|onset| onset.abs_diff(at))
            .unwrap_or(at)
    };
    let mut found = Vec::new();
    for span in syllable_spans(samples, sample_rate, slicing)? {
        let (start, end) = (placed(span.start), placed(span.end));
        if start >= end {
            continue;
        }
        let partials = partials(&samples[start..end], sample_rate)?;
        for note in strongest(partials, options.voices) {
            found.push((start, end, note));
        }
    }
    let loudest = found
        .iter()
        .map(|(_, _, note)| note.level)
        .fold(0.0, f32::max);
    Ok(found
        .into_iter()
        .map(|(start, end, note)| HeardNote {
            start,
            end,
            key: note.key.round() as u8,
            velocity: velocity(note.level, loudest),
            bend: Vec::new(),
        })
        .collect())
}

/// The peaks of the averaged spectrum of `part`.
fn partials(part: &[f32], sample_rate: u32) -> Result<Vec<Partial>, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, CHORD_FRAME_SECS, CHORD_HOP_FRACTION);
    let mut total = vec![0.0_f32; layout.size / 2 + 1];
    let mut frames = 0;
    for_each_frame(part, layout, |magnitudes| {
        frames += 1;
        for (sum, magnitude) in total.iter_mut().zip(magnitudes) {
            *sum += magnitude;
        }
    })?;
    let floor = CHORD_PEAK_FLOOR * total.iter().copied().fold(0.0, f32::max);
    let bin_hz = layout.bin_hz(1, sample_rate);
    Ok((1..total.len().saturating_sub(1))
        .filter(|bin| {
            let level = total[*bin];
            level > floor && level >= total[bin - 1] && level > total[bin + 1]
        })
        .map(|bin| {
            // The top of a parabola through the logs of the three bins.
            let log = |bin: usize| (total[bin] + EPSILON).ln();
            let (left, middle, right) = (log(bin - 1), log(bin), log(bin + 1));
            let curve = left - 2.0 * middle + right;
            let offset = if curve.abs() > EPSILON {
                0.5 * (left - right) / curve
            } else {
                0.0
            };
            Partial {
                key: A4_MIDI + SEMITONES * ((bin as f32 + offset) * bin_hz / A4_HZ).log2(),
                level: total[bin] / frames as f32,
            }
        })
        .collect())
}

/// Up to `voices` notes that explain `partials`, strongest first.
fn strongest(mut partials: Vec<Partial>, voices: usize) -> Vec<Partial> {
    let mut notes: Vec<Partial> = Vec::new();
    while notes.len() < voices {
        let best = partials
            .iter()
            .filter(|partial| CHORD_KEYS.contains(&partial.key) && partial.level > 0.0)
            .map(|partial| {
                let sum: f32 = partials
                    .iter()
                    .filter_map(|other| harmonic(*partial, *other).map(|n| other.level / n as f32))
                    .sum();
                (*partial, sum)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((note, _)) = best else {
            break;
        };
        for partial in &mut partials {
            match harmonic(note, *partial) {
                // The note itself, and what else rounds to its key.
                Some(1) => partial.level = 0.0,
                Some(n) => {
                    let share = note.level * CHORD_HARMONIC_SHARE / n as f32;
                    partial.level = (partial.level - share).max(0.0);
                }
                None => {}
            }
        }
        let known = notes
            .iter()
            .any(|other| other.key.round() == note.key.round());
        let floor = CHORD_NOTE_FLOOR * notes.iter().map(|n| n.level).fold(0.0, f32::max);
        if !known && note.level >= floor {
            notes.push(note);
        }
    }
    notes
}

/// Which harmonic of `note` the partial `other` is, from 1.
fn harmonic(note: Partial, other: Partial) -> Option<usize> {
    (1..=CHORD_HARMONICS).find(|n| {
        let key = note.key + SEMITONES * (*n as f32).log2();
        (other.key - key).abs() <= CHORD_HARMONIC_FIT
    })
}
