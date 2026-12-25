//! Pitch-synchronous overlap-add.
//!
//! The voice is cut into grains two periods long, one around each mark.
//! Laying them out closer together raises the pitch, and repeating or
//! skipping some changes the length. Each grain keeps the shape of the
//! vocal tract, so the formants stay put; reading a grain faster or slower
//! moves them on purpose. Grains laid out where they came from add up to
//! the source exactly.

use std::f64::consts::PI;
use std::ops::Range;

use super::config::{OCTAVE, RESYNC, UNITY_RATE};
use super::curve::{TimeMap, db_gain};
use super::marks::{Mark, VoiceMarks};
use super::sinc::Sinc;
use super::types::PitchDoc;
use crate::edit::AudioDoc;

/// What happens to the audio at each hop of the source.
struct Treatment {
    hop: usize,
    shift: Vec<f32>,
    formant: Vec<f32>,
    gain: Vec<f32>,
}

impl Treatment {
    fn new(doc: &PitchDoc) -> Self {
        let hops = doc.track.pitch.len();
        let mut formant = vec![0.0; hops];
        let mut gain = vec![1.0; hops];
        for note in &doc.notes {
            formant[doc.hops(note)].fill(note.formant);
            gain[doc.hops(note)].fill(db_gain(note.gain_db));
        }
        Self {
            hop: doc.track.hop,
            shift: doc.shifts(),
            formant,
            gain,
        }
    }

    /// A curve at a source frame, between its two hops.
    fn value(&self, curve: &[f32], at: f64) -> f64 {
        let position = (at / self.hop as f64).max(0.0);
        let index = position as usize;
        let last = curve.last().copied().unwrap_or(0.0);
        let near = curve.get(index).copied().unwrap_or(last);
        let far = curve.get(index + 1).copied().unwrap_or(last);
        f64::from(near) + f64::from(far - near) * position.fract()
    }
}

/// One grain ready to add.
struct Grain {
    /// Middle in the source and in the result.
    source: f64,
    at: f64,
    /// Lengths of the fades on each side, in result frames.
    left: f64,
    right: f64,
    /// Source frames read per result frame; negative reads backwards.
    speed: f64,
    gain: f64,
}

/// The audio with the edits of `doc` made. Slow: run it off the UI thread.
pub fn render(audio: &AudioDoc, doc: &PitchDoc) -> AudioDoc {
    let marks = VoiceMarks::find(audio, doc);
    render_part(audio, doc, &marks, 0..doc.out_frames())
}

/// The frames `part` of what `render` makes, without rendering the rest.
/// `marks` are those of the same audio; edits to the notes keep them.
pub fn render_part(
    audio: &AudioDoc,
    doc: &PitchDoc,
    marks: &VoiceMarks,
    part: Range<usize>,
) -> AudioDoc {
    let frames = doc.out_frames();
    let end = part.end.min(frames);
    let part = part.start.min(end)..end;
    let mut result = AudioDoc::silent(audio.sample_rate, audio.planes.len(), part.len());
    let grains = lay_out(
        &marks.0,
        &Treatment::new(doc),
        &doc.time_map(),
        frames as f64,
    );
    let sinc = Sinc::new();
    let mut weight = vec![0.0_f32; part.len()];
    for grain in &grains {
        add(audio, grain, &sinc, &mut result, &mut weight, part.start);
    }
    // Grains packed closer than their fades overlap more than once.
    for plane in &mut result.planes {
        for (sample, weight) in plane.iter_mut().zip(&weight) {
            *sample /= weight.max(1.0);
        }
    }
    result
}

/// Distance from mark `index` to the one before and the one after.
fn sides(marks: &[Mark], index: usize) -> (f64, f64) {
    let at = marks[index].at;
    let before = index.checked_sub(1).map(|before| at - marks[before].at);
    let after = marks.get(index + 1).map(|after| after.at - at);
    let left = before.or(after).unwrap_or(1.0);
    (left, after.unwrap_or(left))
}

fn nearest(marks: &[Mark], at: f64) -> usize {
    let after = marks.partition_point(|mark| mark.at < at);
    let before = after.saturating_sub(1);
    match (marks.get(before), marks.get(after)) {
        (Some(a), Some(b)) if at - a.at > b.at - at => after,
        (_, None) => marks.len().saturating_sub(1),
        _ => before,
    }
}

/// Picks a source mark for every grain of the result and spaces them.
fn lay_out(marks: &[Mark], treatment: &Treatment, map: &TimeMap, frames: f64) -> Vec<Grain> {
    let mut grains = Vec::new();
    let mut at = 0.0;
    let mut last = None;
    let mut backwards = false;
    while at <= frames {
        let index = nearest(marks, map.source(at));
        let mark = marks[index];
        let (left, right) = sides(marks, index);
        let gain = treatment.value(&treatment.gain, mark.at);
        // Repeating a piece of noise makes it buzz, unless every other copy
        // plays backwards.
        backwards = !mark.voiced && last == Some(index) && !backwards;
        last = Some(index);
        let sung = mark.voiced && marks.get(index + 1).is_some_and(|next| next.voiced);
        let formant = if mark.voiced {
            2.0_f64.powf(treatment.value(&treatment.formant, mark.at) / OCTAVE)
        } else {
            1.0
        };
        let space = if sung {
            right / 2.0_f64.powf(treatment.value(&treatment.shift, mark.at) / OCTAVE)
        } else {
            unvoiced_space(marks, index, map, at, right)
        };
        let (left, right) = if backwards {
            (right, left)
        } else {
            (left, right)
        };
        // Grains further apart than their fades overlap less than once.
        let sparse = if sung { space * formant / right } else { 1.0 };
        grains.push(Grain {
            source: mark.at,
            at,
            left: left / formant,
            right: right / formant,
            speed: if backwards { -formant } else { formant },
            gain: gain * sparse.max(1.0),
        });
        at += space;
    }
    grains
}

/// Distance to the grain after an unvoiced one. At the original speed it
/// lands on the next mark's own place, so the audio passes unchanged again
/// after a shifted note.
fn unvoiced_space(marks: &[Mark], index: usize, map: &TimeMap, at: f64, right: f64) -> f64 {
    let Some(next) = marks.get(index + 1) else {
        return right;
    };
    let (place, rate) = map.result(next.at);
    let space = place - at;
    let near = right * RESYNC..=right * (1.0 + RESYNC);
    if (rate - 1.0).abs() < UNITY_RATE && near.contains(&space) {
        space
    } else {
        right
    }
}

/// Adds the frames of `grain` that fall inside `result`, whose first frame is
/// frame `start` of the whole.
fn add(
    audio: &AudioDoc,
    grain: &Grain,
    sinc: &Sinc,
    result: &mut AudioDoc,
    weight: &mut [f32],
    start: usize,
) {
    let first = ((grain.at - grain.left).ceil().max(0.0) as usize).max(start);
    let last = (grain.at + grain.right).floor() + 1.0;
    let last = (last.max(0.0) as usize).min(start + weight.len());
    for frame in first..last {
        let away = frame as f64 - grain.at;
        let side = if away < 0.0 { grain.left } else { grain.right };
        let fade = 0.5 + 0.5 * (PI * (away / side).clamp(-1.0, 1.0)).cos();
        weight[frame - start] += fade as f32;
        let level = (fade * grain.gain) as f32;
        let source = grain.source + away * grain.speed;
        for (input, output) in audio.planes.iter().zip(&mut result.planes) {
            output[frame - start] += level * sinc.read(input, source, grain.speed.abs());
        }
    }
}
