//! Root pitch of a one-shot by YIN on the steady part.

use super::level::to_db;
use crate::config::{
    A4_HZ, A4_MIDI, EPSILON, PITCH_CLASS_NAMES, PITCH_CLASSES, PITCH_DECIMATED_RATE,
    PITCH_FRAME_SECS, PITCH_HOP_SECS, PITCH_MAX_HZ, PITCH_MAX_SECS, PITCH_MIN_CONFIDENCE,
    PITCH_MIN_HZ, PITCH_MIN_STABLE_FRAMES, PITCH_SILENCE_DB, PITCH_STABLE_CENTS,
    PITCH_YIN_THRESHOLD, SEGMENT_PITCH_MIN_HZ, SEMITONES,
};
use crate::types::RootPitch;

/// Cents per semitone.
const CENTS: f32 = 100.0;
/// MIDI note numbers per octave, for note names. MIDI 60 is C4.
const MIDI_OCTAVE_OFFSET: i32 = 1;

/// The steady pitch of a one-shot, or `None` when it has none.
///
/// Method: box-filter and decimate to about `PITCH_DECIMATED_RATE`, then run
/// YIN (cumulative mean normalized difference, first dip under
/// `PITCH_YIN_THRESHOLD`, parabolic interpolation) on 100 ms frames every
/// 10 ms over the first `PITCH_MAX_SECS`. Frames quieter than
/// `PITCH_SILENCE_DB` under the loudest are skipped. The longest run of
/// voiced frames that stay within `PITCH_STABLE_CENTS` of each other wins,
/// so an 808's opening glide is ignored; its median is the pitch.
/// Confidence is the run's share of the sounding frames times its mean
/// periodicity. Noisy hits (hats, snares, claps) find no long run and get
/// `None`. Octave errors are possible on sounds with a weak fundamental.
pub fn root_pitch(samples: &[f32], sample_rate: u32) -> Option<RootPitch> {
    pitch_above(samples, sample_rate, PITCH_MIN_HZ)
}

/// `root_pitch` of a cut-out part of a sound. A part too short to hold the
/// lowest root pitch is searched again from `SEGMENT_PITCH_MIN_HZ`, which
/// takes about 120 ms.
pub fn segment_pitch(samples: &[f32], sample_rate: u32) -> Option<RootPitch> {
    root_pitch(samples, sample_rate)
        .or_else(|| pitch_above(samples, sample_rate, SEGMENT_PITCH_MIN_HZ))
}

/// `root_pitch` looking no lower than `min_hz`.
fn pitch_above(samples: &[f32], sample_rate: u32, min_hz: f32) -> Option<RootPitch> {
    let factor = (sample_rate / PITCH_DECIMATED_RATE).max(1) as usize;
    let rate = sample_rate as f32 / factor as f32;
    let limit = ((PITCH_MAX_SECS * sample_rate as f32) as usize).min(samples.len());
    let start = first_sound(&samples[..limit])?;
    let decimated: Vec<f32> = samples[start..limit]
        .chunks(factor)
        .map(|chunk| chunk.iter().sum::<f32>() / chunk.len() as f32)
        .collect();
    let max_lag = (rate / min_hz).ceil() as usize;
    let min_lag = ((rate / PITCH_MAX_HZ).floor() as usize).max(2);
    let window = ((PITCH_FRAME_SECS * rate) as usize).max(max_lag + 1);
    let hop = ((PITCH_HOP_SECS * rate) as usize).max(1);
    if decimated.len() < window + max_lag {
        return None;
    }
    let frames: Vec<(f32, Option<(f32, f32)>)> = (0..=decimated.len() - window - max_lag)
        .step_by(hop)
        .map(|offset| {
            let frame = &decimated[offset..offset + window + max_lag];
            let rms = (frame[..window].iter().map(|v| v * v).sum::<f32>() / window as f32).sqrt();
            (
                rms,
                yin(frame, window, min_lag, max_lag).map(|(lag, d)| (rate / lag, d)),
            )
        })
        .collect();
    let loudest = frames.iter().map(|(rms, _)| *rms).fold(0.0, f32::max);
    if loudest <= EPSILON {
        return None;
    }
    let floor = to_db(loudest) - PITCH_SILENCE_DB;
    let sounding: Vec<Option<(f32, f32)>> = frames
        .into_iter()
        .filter(|(rms, _)| to_db(*rms) >= floor)
        .map(|(_, pitch)| pitch.map(|(hz, d)| (hz_to_midi(hz), d)))
        .collect();
    let run = longest_stable_run(&sounding)?;
    if run.len() < PITCH_MIN_STABLE_FRAMES {
        return None;
    }
    let mut notes: Vec<f32> = run.iter().map(|(midi, _)| *midi).collect();
    notes.sort_by(f32::total_cmp);
    let midi_float = notes[notes.len() / 2];
    let periodicity = 1.0 - run.iter().map(|(_, d)| *d).sum::<f32>() / run.len() as f32;
    let confidence =
        (run.len() as f32 / sounding.len().max(1) as f32 * periodicity).clamp(0.0, 1.0);
    if confidence < PITCH_MIN_CONFIDENCE {
        return None;
    }
    let nearest = midi_float.round().clamp(0.0, 127.0);
    let midi = nearest as u8;
    Some(RootPitch {
        midi,
        name: note_name(midi),
        hz: A4_HZ * 2.0_f32.powf((midi_float - A4_MIDI) / SEMITONES),
        cents: ((midi_float - nearest) * CENTS).clamp(-CENTS / 2.0, CENTS / 2.0),
        confidence,
    })
}

/// Note name with octave, MIDI 60 = "C4".
pub fn note_name(midi: u8) -> String {
    let class = PITCH_CLASS_NAMES[usize::from(midi) % PITCH_CLASSES];
    let octave = i32::from(midi) / PITCH_CLASSES as i32 - MIDI_OCTAVE_OFFSET;
    format!("{class}{octave}")
}

fn hz_to_midi(hz: f32) -> f32 {
    A4_MIDI + SEMITONES * (hz / A4_HZ).log2()
}

fn first_sound(samples: &[f32]) -> Option<usize> {
    let peak = samples.iter().fold(0.0_f32, |top, v| top.max(v.abs()));
    if peak <= EPSILON {
        return None;
    }
    let threshold = peak * 10.0_f32.powf(-PITCH_SILENCE_DB / 20.0);
    samples.iter().position(|v| v.abs() >= threshold)
}

/// Lag and aperiodicity (0 periodic, 1 noise) of the first YIN dip, or `None`.
fn yin(frame: &[f32], window: usize, min_lag: usize, max_lag: usize) -> Option<(f32, f32)> {
    let mut difference = vec![0.0_f32; max_lag + 1];
    for (lag, slot) in difference.iter_mut().enumerate().skip(1) {
        *slot = frame[..window]
            .iter()
            .zip(&frame[lag..lag + window])
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
    }
    let mut normalized = vec![1.0_f32; max_lag + 1];
    let mut running = 0.0_f32;
    for lag in 1..=max_lag {
        running += difference[lag];
        normalized[lag] = if running > EPSILON {
            difference[lag] * lag as f32 / running
        } else {
            1.0
        };
    }
    let mut lag = min_lag;
    while lag < max_lag {
        if normalized[lag] < PITCH_YIN_THRESHOLD {
            while lag + 1 < max_lag && normalized[lag + 1] < normalized[lag] {
                lag += 1;
            }
            return Some((parabolic(&normalized, lag), normalized[lag].clamp(0.0, 1.0)));
        }
        lag += 1;
    }
    None
}

fn parabolic(values: &[f32], index: usize) -> f32 {
    let (Some(left), Some(right)) = (
        index.checked_sub(1).and_then(|i| values.get(i)),
        values.get(index + 1),
    ) else {
        return index as f32;
    };
    let centre = values[index];
    let denominator = left - 2.0 * centre + right;
    if denominator.abs() <= EPSILON {
        return index as f32;
    }
    index as f32 + 0.5 * (left - right) / denominator
}

/// Longest run of consecutive voiced frames whose pitch stays within
/// `PITCH_STABLE_CENTS` of the run's first frame.
fn longest_stable_run(frames: &[Option<(f32, f32)>]) -> Option<Vec<(f32, f32)>> {
    let tolerance = PITCH_STABLE_CENTS / CENTS;
    let mut best: Vec<(f32, f32)> = Vec::new();
    let mut current: Vec<(f32, f32)> = Vec::new();
    for frame in frames {
        match frame {
            Some(pitch)
                if current
                    .first()
                    .is_some_and(|first| (pitch.0 - first.0).abs() <= tolerance) =>
            {
                current.push(*pitch);
            }
            Some(pitch) => {
                if current.len() > best.len() {
                    best = std::mem::take(&mut current);
                }
                current = vec![*pitch];
            }
            None => {
                if current.len() > best.len() {
                    best = std::mem::take(&mut current);
                }
                current.clear();
            }
        }
    }
    if current.len() > best.len() {
        best = current;
    }
    (!best.is_empty()).then_some(best)
}
