//! Splits audio into its harmonic and percussive parts.

use std::collections::VecDeque;

use realfft::RealFftPlanner;
use realfft::num_complex::Complex;

use super::config::{ISOLATE_FRAME_SECS, ISOLATE_OVERLAP, ISOLATE_RADIUS};
use super::types::IsolatePart;

/// One frame of the transform and its magnitudes.
struct Frame {
    spectrum: Vec<Complex<f32>>,
    magnitudes: Vec<f32>,
}

/// The harmonic or percussive part of `samples`, the same length.
///
/// Median filtering of the magnitude spectrogram (Fitzgerald 2010): a held
/// tone is a line along time, so a median over neighbouring frames keeps it
/// and drops hits. A hit is a line along frequency, so a median over
/// neighbouring bins does the opposite. The two medians make a soft mask,
/// so the harmonic and percussive parts of one sound add up to it again.
/// Consonants and breaths go with the hits. This is no vocal isolation.
pub(super) fn split_layer(samples: &[f32], sample_rate: u32, percussive: bool) -> Vec<f32> {
    let size = ((ISOLATE_FRAME_SECS * sample_rate as f32) as usize)
        .max(ISOLATE_OVERLAP * 2)
        .next_power_of_two();
    let hop = size / ISOLATE_OVERLAP;
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(size);
    let inverse = planner.plan_fft_inverse(size);
    // The square root of a Hann window on both sides overlaps to a constant.
    let window: Vec<f32> = (0..size)
        .map(|index| (std::f32::consts::PI * index as f32 / size as f32).sin())
        .collect();
    let scale = 2.0 / (size * ISOLATE_OVERLAP) as f32;
    let bins = size / 2 + 1;
    let mut output = vec![0.0_f32; samples.len()];
    // Frame n starts at (n + 1) * hop - size, so the first and last samples
    // lie under as many windows as the others.
    let start = |frame: usize| (frame + 1) as isize * hop as isize - size as isize;
    let count = samples.len().div_ceil(hop) + ISOLATE_OVERLAP - 1;
    let analyse = |frame: usize| {
        let mut input = forward.make_input_vec();
        for (index, slot) in input.iter_mut().enumerate() {
            *slot = usize::try_from(start(frame) + index as isize)
                .ok()
                .and_then(|at| samples.get(at))
                .map_or(0.0, |sample| sample * window[index]);
        }
        let mut spectrum = forward.make_output_vec();
        // The buffers come from the plan, so their lengths always fit.
        let _ = forward.process(&mut input, &mut spectrum);
        let magnitudes = spectrum.iter().map(|bin| bin.norm()).collect();
        Frame {
            spectrum,
            magnitudes,
        }
    };
    // Frames within the radius of the current one, which sits at `centre`.
    let mut near: VecDeque<Frame> = (0..count.min(ISOLATE_RADIUS)).map(&analyse).collect();
    let mut centre = 0;
    let mut scratch = Vec::with_capacity(2 * ISOLATE_RADIUS + 1);
    let mut block = inverse.make_output_vec();
    for frame in 0..count {
        if frame + ISOLATE_RADIUS < count {
            near.push_back(analyse(frame + ISOLATE_RADIUS));
        }
        if centre > ISOLATE_RADIUS {
            near.pop_front();
            centre -= 1;
        }
        let mut masked = near[centre].spectrum.clone();
        for (bin, value) in masked.iter_mut().enumerate() {
            scratch.clear();
            scratch.extend(near.iter().map(|other| other.magnitudes[bin]));
            let harmonic = median(&mut scratch).powi(2);
            let around = bin.saturating_sub(ISOLATE_RADIUS)..(bin + ISOLATE_RADIUS + 1).min(bins);
            scratch.clear();
            scratch.extend_from_slice(&near[centre].magnitudes[around]);
            let hit = median(&mut scratch).powi(2);
            let total = harmonic + hit;
            let share = if total > 0.0 { hit / total } else { 0.5 };
            *value *= if percussive { share } else { 1.0 - share };
        }
        centre += 1;
        // A real signal has no phase at the lowest and highest bin.
        masked[0].im = 0.0;
        masked[bins - 1].im = 0.0;
        let _ = inverse.process(&mut masked, &mut block);
        for (index, value) in block.iter().enumerate() {
            let at = usize::try_from(start(frame) + index as isize).ok();
            if let Some(slot) = at.and_then(|at| output.get_mut(at)) {
                *slot += value * window[index] * scale;
            }
        }
    }
    output
}

fn median(values: &mut [f32]) -> f32 {
    let middle = values.len() / 2;
    *values.select_nth_unstable_by(middle, f32::total_cmp).1
}

/// `part` of the channel pair `left` and `right`: what both share, or how
/// they differ.
pub(super) fn split_width(left: &mut [f32], right: &mut [f32], part: IsolatePart) {
    for (left, right) in left.iter_mut().zip(right) {
        if part == IsolatePart::Side {
            let side = (*left - *right) * 0.5;
            (*left, *right) = (side, -side);
        } else {
            let mid = (*left + *right) * 0.5;
            (*left, *right) = (mid, mid);
        }
    }
}
