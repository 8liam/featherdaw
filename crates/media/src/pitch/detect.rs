//! Following the pitch and the level of one voice.

use std::sync::Arc;

use studio_plugin::builtin::PitchDetector;

use super::config::{
    BRIDGE_SECONDS, DETECT_PEAK, HOP_SECONDS, MEDIAN_FRAMES, MIN_RUN_SECONDS, OCTAVE, REFERENCE_HZ,
    REFERENCE_KEY, SILENT_PEAK, VOICE_HIGH_HZ, VOICE_LOW_HZ, VOICED_LEVEL,
};
use super::segment::segment;
use super::types::{PitchDoc, PitchSettings, PitchTrack};
use crate::edit::AudioDoc;

/// The mean of the channels.
pub(super) fn mono(audio: &AudioDoc) -> Vec<f32> {
    let gain = 1.0 / audio.planes.len().max(1) as f32;
    (0..audio.frames())
        .map(|frame| {
            let sum: f32 = audio
                .planes
                .iter()
                .filter_map(|plane| plane.get(frame))
                .sum();
            sum * gain
        })
        .collect()
}

/// Follows the pitch of `audio` and splits it into unedited notes. Slow:
/// run it off the UI thread.
pub fn detect(audio: &AudioDoc) -> PitchDoc {
    let samples = mono(audio);
    let mut track = follow(&samples, audio.sample_rate);
    let notes = segment(&mut track);
    PitchDoc {
        track: Arc::new(track),
        notes,
        settings: PitchSettings::default(),
    }
}

fn follow(samples: &[f32], sample_rate: u32) -> PitchTrack {
    let rate = f64::from(sample_rate.max(1));
    let hop = ((rate * HOP_SECONDS).round() as usize).max(1);
    let level = levels(samples, hop);
    let mut track = PitchTrack {
        sample_rate,
        frames: samples.len(),
        hop,
        pitch: vec![None; level.len()],
        level,
    };
    let peak = samples.iter().fold(0.0_f32, |top, v| top.max(v.abs()));
    if peak <= SILENT_PEAK {
        return track;
    }
    let mut detector = PitchDetector::default();
    detector.allocate(rate, 1);
    detector.set_range(VOICE_LOW_HZ, VOICE_HIGH_HZ);
    detector.set_hop(hop);
    let span = detector.span();
    let gain = DETECT_PEAK / peak;
    let loudest = track.level.iter().copied().fold(0.0, f32::max);
    let hops = track.pitch.len();
    // An analysis ending at frame `e` compares the window that starts at
    // `e - span` with one a period later, so it hears the middle of the two:
    // half a period past `e - 3/4 span`. Silence before the first frame and
    // after the last lets the analyses reach both ends.
    let lead = span;
    let fed = lead + hops * hop + span;
    let mut analysis = 0;
    for index in 0..fed {
        let sample = index
            .checked_sub(lead)
            .and_then(|frame| samples.get(frame))
            .map_or(0.0, |sample| sample * gain);
        if !detector.push(sample) {
            continue;
        }
        analysis += 1;
        let Some(found) = detector.latest() else {
            continue;
        };
        let end = analysis as f64 * hop as f64 - lead as f64;
        let heard = end - span as f64 * 0.75 + rate / found.frequency / 2.0;
        let at = (heard / hop as f64).round();
        if at < 0.0 || at as usize >= hops {
            continue;
        }
        let at = at as usize;
        if track.level[at] > loudest * VOICED_LEVEL {
            track.pitch[at] = Some(key_of(found.frequency) as f32);
        }
    }
    clean(&mut track.pitch, rate / hop as f64);
    track
}

/// The MIDI key of a frequency, with its fraction.
pub(super) fn key_of(hz: f64) -> f64 {
    REFERENCE_KEY + OCTAVE * (hz / REFERENCE_HZ).log2()
}

/// The frequency of a MIDI key.
pub(super) fn hz_of(key: f64) -> f64 {
    REFERENCE_HZ * 2.0_f64.powf((key - REFERENCE_KEY) / OCTAVE)
}

/// RMS over two hops around each hop position.
fn levels(samples: &[f32], hop: usize) -> Vec<f32> {
    (0..samples.len().div_ceil(hop))
        .map(|index| {
            let middle = index * hop;
            let part = &samples[middle.saturating_sub(hop)..(middle + hop).min(samples.len())];
            let sum: f64 = part.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
            (sum / part.len().max(1) as f64).sqrt() as f32
        })
        .collect()
}

/// The stretches of `Some`, as index ranges.
pub(super) fn runs(pitch: &[Option<f32>]) -> Vec<std::ops::Range<usize>> {
    let mut runs = Vec::new();
    let mut start = None;
    for (index, value) in pitch.iter().chain([&None]).enumerate() {
        match (value, start) {
            (Some(_), None) => start = Some(index),
            (None, Some(first)) => {
                runs.push(first..index);
                start = None;
            }
            _ => {}
        }
    }
    runs
}

/// Bridges short gaps, drops short runs and removes single wrong pitches.
fn clean(pitch: &mut [Option<f32>], hops_per_second: f64) {
    let hops = |seconds: f64| (seconds * hops_per_second).round() as usize;
    let found = runs(pitch);
    for pair in found.windows(2) {
        let gap = pair[0].end..pair[1].start;
        let (Some(from), Some(to)) = (pitch[gap.start - 1], pitch[gap.end]) else {
            continue;
        };
        if gap.len() > hops(BRIDGE_SECONDS) || f64::from((from - to).abs()) > OCTAVE / 2.0 {
            continue;
        }
        let steps = (gap.len() + 1) as f32;
        for (step, index) in gap.enumerate() {
            pitch[index] = Some(from + (to - from) * (step + 1) as f32 / steps);
        }
    }
    for run in runs(pitch) {
        if run.len() < hops(MIN_RUN_SECONDS) {
            pitch[run].fill(None);
            continue;
        }
        let sung: Vec<f32> = pitch[run.clone()].iter().flatten().copied().collect();
        for (offset, index) in run.enumerate() {
            // The window shrinks at the ends, so a scoop keeps its shape.
            let reach = (MEDIAN_FRAMES / 2).min(offset).min(sung.len() - 1 - offset);
            pitch[index] = Some(median(&sung[offset - reach..=offset + reach]));
        }
    }
}

/// The middle value; 0 for an empty slice.
pub(super) fn median(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(0.0)
}
