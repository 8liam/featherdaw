//! The edit operations.

use studio_core::{FadeCurve, fade_gain};

use super::isolate::{split_layer, split_width};

use super::config::{DB_PER_DECADE, DEFAULT_NORMALIZE_DB, NOISE_WINDOW};
use super::error::AudioEditError;
use super::noise::NoiseProfile;
use super::types::{AudioDoc, EditMemory, EditOp, FrameRange, IsolatePart};
use crate::integrated_loudness_channels;

/// Applies `op` to `doc`. Cut and copy fill the clipboard in `memory` and
/// paste reads it; learning and reducing noise share the profile there. On
/// an error neither changes.
pub fn apply_op(
    doc: &mut AudioDoc,
    memory: &mut EditMemory,
    op: &EditOp,
) -> Result<(), AudioEditError> {
    match *op {
        EditOp::Cut { range } => {
            check_range(doc, range)?;
            check_leaves_audio(doc, range.len())?;
            memory.clipboard = Some(slice(doc, range));
            remove(doc, range);
        }
        EditOp::Copy { range } => {
            check_range(doc, range)?;
            memory.clipboard = Some(slice(doc, range));
        }
        EditOp::Paste { at } => {
            check_position(doc, at)?;
            let clip = memory
                .clipboard
                .as_ref()
                .ok_or(AudioEditError::EmptyClipboard)?;
            let planes = match_channels(clip, doc.planes.len());
            for (plane, insert) in doc.planes.iter_mut().zip(planes) {
                plane.splice(at..at, insert);
            }
        }
        EditOp::Delete { range } => {
            check_range(doc, range)?;
            check_leaves_audio(doc, range.len())?;
            remove(doc, range);
        }
        EditOp::Trim { range } => {
            check_range(doc, range)?;
            for plane in &mut doc.planes {
                plane.truncate(range.end);
                plane.drain(..range.start);
            }
        }
        EditOp::Silence { range } => {
            check_range(doc, range)?;
            each(doc, range, |_, _, sample| *sample = 0.0);
        }
        EditOp::Normalize { range, peak_db } => {
            check_range(doc, range)?;
            let target = level(peak_db.unwrap_or(DEFAULT_NORMALIZE_DB))?;
            let peak = doc.peak_in(range);
            if peak > 0.0 {
                let gain = target / peak;
                each(doc, range, |_, _, sample| *sample *= gain);
            }
        }
        EditOp::NormalizeLoudness { range, lufs } => {
            check_range(doc, range)?;
            let target = level(lufs)?;
            let planes: Vec<&[f32]> = doc
                .planes
                .iter()
                .map(|plane| plane.get(range.start..range.end).unwrap_or(&[]))
                .collect();
            let measured = integrated_loudness_channels(&planes, doc.sample_rate)
                .ok_or(AudioEditError::NoLoudness)?;
            let gain = target / level(measured)?;
            each(doc, range, |_, _, sample| *sample *= gain);
        }
        EditOp::RemoveDc { range } => {
            check_range(doc, range)?;
            for plane in &mut doc.planes {
                if let Some(part) = plane.get_mut(range.start..range.end) {
                    let sum: f64 = part.iter().map(|sample| f64::from(*sample)).sum();
                    let mean = (sum / part.len() as f64) as f32;
                    part.iter_mut().for_each(|sample| *sample -= mean);
                }
            }
        }
        EditOp::CrossfadeLoop { range, fade } => {
            check_range(doc, range)?;
            crossfade_loop(doc, range, fade)?;
        }
        EditOp::LearnNoise { range } => {
            check_range(doc, range)?;
            if range.len() < NOISE_WINDOW {
                return Err(AudioEditError::NoiseTooShort {
                    frames: range.len(),
                    needed: NOISE_WINDOW,
                });
            }
            memory.noise = Some(NoiseProfile::learn(&doc.planes, range));
        }
        EditOp::ReduceNoise { range, amount } => {
            check_range(doc, range)?;
            if !(0.0..=1.0).contains(&amount) {
                return Err(AudioEditError::NoiseAmount(amount));
            }
            let noise = memory
                .noise
                .as_ref()
                .ok_or(AudioEditError::NoNoiseProfile)?;
            noise.reduce(&mut doc.planes, range, amount);
        }
        EditOp::Reverse { range } => {
            check_range(doc, range)?;
            for plane in &mut doc.planes {
                if let Some(part) = plane.get_mut(range.start..range.end) {
                    part.reverse();
                }
            }
        }
        EditOp::FadeIn { range, curve } => {
            check_range(doc, range)?;
            each(doc, range, |index, len, sample| {
                *sample *= fade_gain(curve, ramp(index, len));
            });
        }
        EditOp::FadeOut { range, curve } => {
            check_range(doc, range)?;
            each(doc, range, |index, len, sample| {
                *sample *= fade_gain(curve, 1.0 - ramp(index, len));
            });
        }
        EditOp::Gain { range, db } => {
            check_range(doc, range)?;
            let gain = level(db)?;
            each(doc, range, |_, _, sample| *sample *= gain);
        }
        EditOp::InsertSilence { at, frames } => {
            check_position(doc, at)?;
            for plane in &mut doc.planes {
                plane.splice(at..at, std::iter::repeat_n(0.0, frames));
            }
        }
        EditOp::Isolate { range, part } => {
            check_range(doc, range)?;
            isolate(doc, range, part)?;
        }
    }
    Ok(())
}

fn isolate(doc: &mut AudioDoc, range: FrameRange, part: IsolatePart) -> Result<(), AudioEditError> {
    let rate = doc.sample_rate;
    match part {
        IsolatePart::Harmonic | IsolatePart::Percussive => {
            for plane in &mut doc.planes {
                let kept = &mut plane[range.start..range.end];
                let layer = split_layer(kept, rate, part == IsolatePart::Percussive);
                kept.copy_from_slice(&layer);
            }
        }
        IsolatePart::Mid | IsolatePart::Side => {
            let [left, right] = doc.planes.as_mut_slice() else {
                return Err(AudioEditError::NotStereo(doc.channels()));
            };
            split_width(
                &mut left[range.start..range.end],
                &mut right[range.start..range.end],
                part,
            );
        }
    }
    Ok(())
}

fn check_range(doc: &AudioDoc, range: FrameRange) -> Result<(), AudioEditError> {
    let frames = doc.frames();
    if range.start < range.end && range.end <= frames {
        Ok(())
    } else {
        Err(AudioEditError::Range {
            start: range.start,
            end: range.end,
            frames,
        })
    }
}

fn check_position(doc: &AudioDoc, at: usize) -> Result<(), AudioEditError> {
    let frames = doc.frames();
    if at <= frames {
        Ok(())
    } else {
        Err(AudioEditError::Position { at, frames })
    }
}

fn check_leaves_audio(doc: &AudioDoc, removed: usize) -> Result<(), AudioEditError> {
    if removed < doc.frames() {
        Ok(())
    } else {
        Err(AudioEditError::WouldEmpty)
    }
}

/// A linear amplitude for `db`.
fn level(db: f32) -> Result<f32, AudioEditError> {
    if db.is_finite() {
        Ok(10.0_f32.powf(db / DB_PER_DECADE))
    } else {
        Err(AudioEditError::Level(db))
    }
}

/// 0 at the first frame of a fade, 1 at the last.
fn ramp(index: usize, len: usize) -> f32 {
    if len <= 1 {
        1.0
    } else {
        index as f32 / (len - 1) as f32
    }
}

/// Blends the last `fade` frames of `range` into what comes before its
/// start, so the jump from the end back to the start continues the wave. At
/// frame 0 the end is blended into the start instead and then removed.
fn crossfade_loop(
    doc: &mut AudioDoc,
    range: FrameRange,
    fade: usize,
) -> Result<(), AudioEditError> {
    let half = range.len() / 2;
    let longest = if range.start == 0 {
        half
    } else {
        half.min(range.start)
    };
    if fade == 0 || fade > longest {
        return Err(AudioEditError::LoopFade { fade, longest });
    }
    let tail = range.end - fade;
    // Both cases mix the tail, fading out, with what the loop continues
    // into, fading in: the last mixed frame is the one before the start.
    let (from, onto) = if range.start == 0 {
        (0, 0)
    } else {
        (range.start - fade, tail)
    };
    for plane in &mut doc.planes {
        let mixed: Vec<f32> = plane
            .get(from..from + fade)
            .unwrap_or(&[])
            .iter()
            .zip(plane.get(tail..range.end).unwrap_or(&[]))
            .enumerate()
            .map(|(index, (rising, falling))| {
                let t = (index + 1) as f32 / fade as f32;
                rising * fade_gain(FadeCurve::EqualPower, t)
                    + falling * fade_gain(FadeCurve::EqualPower, 1.0 - t)
            })
            .collect();
        if let Some(target) = plane.get_mut(onto..onto + fade) {
            target.copy_from_slice(&mixed);
        }
        if range.start == 0 {
            plane.drain(tail..range.end);
        }
    }
    Ok(())
}

/// Calls `change(index in range, range length, sample)` on every sample in
/// `range`.
fn each(doc: &mut AudioDoc, range: FrameRange, mut change: impl FnMut(usize, usize, &mut f32)) {
    let len = range.len();
    for plane in &mut doc.planes {
        if let Some(part) = plane.get_mut(range.start..range.end) {
            for (index, sample) in part.iter_mut().enumerate() {
                change(index, len, sample);
            }
        }
    }
}

pub(super) fn slice(doc: &AudioDoc, range: FrameRange) -> AudioDoc {
    AudioDoc {
        sample_rate: doc.sample_rate,
        planes: doc
            .planes
            .iter()
            .map(|plane| plane.get(range.start..range.end).unwrap_or(&[]).to_vec())
            .collect(),
    }
}

fn remove(doc: &mut AudioDoc, range: FrameRange) {
    for plane in &mut doc.planes {
        plane.drain(range.start..range.end);
    }
}

/// The clipboard's planes for `channels` channels: a mono clip is copied to
/// every channel, a wider clip is averaged down to mono, and otherwise
/// planes are taken in order (the last repeats if there are too few).
fn match_channels(clip: &AudioDoc, channels: usize) -> Vec<Vec<f32>> {
    let have = clip.planes.len();
    if have == channels {
        return clip.planes.clone();
    }
    if channels == 1 && have > 1 {
        let scale = 1.0 / have as f32;
        let mixed = (0..clip.frames())
            .map(|frame| {
                clip.planes
                    .iter()
                    .map(|plane| plane.get(frame).copied().unwrap_or(0.0))
                    .sum::<f32>()
                    * scale
            })
            .collect();
        return vec![mixed];
    }
    (0..channels)
        .map(|channel| {
            clip.planes
                .get(channel.min(have.saturating_sub(1)))
                .cloned()
                .unwrap_or_default()
        })
        .collect()
}
