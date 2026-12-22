//! Transient refinement and grid slicing.

use std::path::Path;

use studio_core::SampleBuffer;

use super::config::{
    BEAT_SLIVER, DEFAULT_SENSITIVITY, MAX_SLICES, MERGE_GAP_SECS, REFINE_RADIUS_SECS,
    RISE_WINDOW_SECS, SENSITIVITY_SPAN,
};
use super::syllables::syllable_spans;
use super::types::{BeatTempo, OnsetSlicing, SliceMode, SlicePoints};
use crate::analyze::mono;
use crate::config::{NATIVE_SAMPLE_RATE, ONSET_DELTA, SECS_PER_MINUTE};
use crate::error::AnalysisError;
use crate::features::{onset_analysis, onset_times};
use crate::loop_tempo::mono_tempo;

/// Decodes `path` at its own sample rate and slices it.
pub fn slice_file(path: &Path, mode: SliceMode) -> Result<SlicePoints, AnalysisError> {
    let buffer = studio_media::decode_file(path, NATIVE_SAMPLE_RATE)?;
    slice_buffer(&buffer, mode)
}

/// Slices a decoded buffer after averaging its channels to mono.
pub fn slice_buffer(buffer: &SampleBuffer, mode: SliceMode) -> Result<SlicePoints, AnalysisError> {
    slice_points(&mono(buffer), buffer.sample_rate, mode)
}

/// Slice starts of mono `samples`. Onset and syllable mode fall back to one slice at
/// frame 0 when they find nothing.
pub fn slice_points(
    samples: &[f32],
    sample_rate: u32,
    mode: SliceMode,
) -> Result<SlicePoints, AnalysisError> {
    if sample_rate == 0 {
        return Err(AnalysisError::InvalidSampleRate);
    }
    if samples.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let length = samples.len();
    let mut bpm = None;
    let mut ends = Vec::new();
    let mut starts: Vec<usize> = match mode {
        SliceMode::Onsets(slicing) => transient_frames(samples, sample_rate, slicing)?,
        SliceMode::Syllables(slicing) => {
            let spans = syllable_spans(samples, sample_rate, slicing)?;
            ends = spans.iter().map(|span| span.end).collect();
            spans.iter().map(|span| span.start as usize).collect()
        }
        SliceMode::Grid { slices } => {
            let count = (slices as usize).clamp(1, MAX_SLICES.min(length));
            (0..count).map(|index| index * length / count).collect()
        }
        SliceMode::Beats { beats, tempo } => {
            let found = match tempo {
                BeatTempo::Fixed(bpm) => bpm,
                BeatTempo::Detect {
                    song_bpm,
                    beats_per_bar,
                } => mono_tempo(samples, sample_rate, beats_per_bar, song_bpm as f32)
                    .unwrap_or(song_bpm),
            };
            bpm = Some(found);
            beat_frames(length, sample_rate, beats, found)
        }
    };
    starts.truncate(MAX_SLICES);
    ends.truncate(MAX_SLICES);
    if starts.is_empty() {
        starts.push(0);
    }
    Ok(SlicePoints {
        sample_rate,
        frames: length as u64,
        starts: starts.into_iter().map(|start| start as u64).collect(),
        ends,
        bpm,
    })
}

/// Starts `beats` beats apart. Each is rounded on its own, so they never
/// drift from the beat.
fn beat_frames(length: usize, sample_rate: u32, beats: f64, bpm: f64) -> Vec<usize> {
    let step = f64::from(sample_rate) * f64::from(SECS_PER_MINUTE) * beats / bpm;
    if !step.is_finite() || step < 1.0 {
        return Vec::new();
    }
    let end = length as f64 - step * BEAT_SLIVER;
    (0..MAX_SLICES)
        .map(|index| index as f64 * step)
        .take_while(|start| *start < end)
        .map(|start| start.round() as usize)
        .collect()
}

/// Sample-accurate transient positions, ascending.
///
/// Spectral-flux onsets (see `onset_analysis`) find each hit to within a
/// flux frame. Each is then moved to the frame within +/-35 ms where the
/// energy of the next 2 ms most exceeds the energy of the 2 ms before. That
/// lands on the first loud sample of a sharp attack. A position closer than
/// the shortest slice to the one before, or to the end, is dropped.
pub fn transient_frames(
    samples: &[f32],
    sample_rate: u32,
    slicing: OnsetSlicing,
) -> Result<Vec<usize>, AnalysisError> {
    let onsets = onset_analysis(samples, sample_rate)?;
    let sensitivity = slicing.sensitivity.clamp(0.0, 1.0);
    let delta = ONSET_DELTA
        * SENSITIVITY_SPAN.powf((DEFAULT_SENSITIVITY - sensitivity) / DEFAULT_SENSITIVITY);
    let coarse = onset_times(&onsets.envelope, onsets.hop_secs, delta);
    let rate = f64::from(sample_rate);
    let window = ((RISE_WINDOW_SECS * rate).round() as usize).max(1);
    let radius = (REFINE_RADIUS_SECS * rate).round() as usize;
    let shortest = (slicing.min_length_secs.max(MERGE_GAP_SECS) * rate).round() as usize;
    // Prefix sums of squared samples give any window's energy in O(1).
    let mut energy = Vec::with_capacity(samples.len() + 1);
    energy.push(0.0_f64);
    let mut total = 0.0_f64;
    for sample in samples {
        total += f64::from(*sample) * f64::from(*sample);
        energy.push(total);
    }
    let sum = |from: usize, to: usize| energy[to.min(samples.len())] - energy[from];
    let mut refined: Vec<usize> = coarse
        .iter()
        .map(|time| (f64::from(*time) * rate).round() as usize)
        .map(|centre| {
            let first = centre.saturating_sub(radius);
            let last = (centre + radius).min(samples.len().saturating_sub(1));
            (first..=last)
                .max_by(|a, b| {
                    let rise = |n: usize| sum(n, n + window) - sum(n.saturating_sub(window), n);
                    rise(*a).total_cmp(&rise(*b))
                })
                .unwrap_or(centre)
        })
        .collect();
    refined.sort_unstable();
    refined.dedup_by(|later, earlier| *later - *earlier < shortest);
    while refined.len() > 1
        && refined
            .last()
            .is_some_and(|start| samples.len() - start < shortest)
    {
        refined.pop();
    }
    Ok(refined)
}
