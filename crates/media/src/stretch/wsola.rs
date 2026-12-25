//! Waveform similarity overlap-add (WSOLA). Grains of the input are laid
//! down at a fixed output hop; each grain is taken near its nominal input
//! position where it best continues the previous grain, so the waveform
//! stays in phase and the pitch does not change.

use std::f32::consts::TAU;

use studio_core::SampleBuffer;

use crate::config::{
    STRETCH_MATCH_BLOCK, STRETCH_MATCH_STRIDE, STRETCH_MIN_WINDOW, STRETCH_TOLERANCE_DIVISOR,
    STRETCH_WEIGHT_FLOOR, STRETCH_WINDOW_SECONDS,
};

/// `buffer` played `ratio` times as long at the same pitch. A ratio of 2.0
/// doubles the length. Runs off the audio thread: it allocates.
pub fn time_stretch(buffer: &SampleBuffer, ratio: f64) -> SampleBuffer {
    let channels = usize::from(buffer.channels.max(1));
    let frames_in = buffer.frames;
    let frames_out = (frames_in as f64 * ratio.max(0.0)).round() as usize;
    if frames_in == 0 || frames_out == 0 || buffer.data.len() < frames_in * channels {
        return SampleBuffer {
            sample_rate: buffer.sample_rate,
            channels: buffer.channels,
            frames: 0,
            data: Box::new([]),
        };
    }
    let window = grain_length(buffer.sample_rate);
    let hop = window / 2;
    let tolerance = window / STRETCH_TOLERANCE_DIVISOR;
    let analysis_hop = hop as f64 / ratio;
    let planes: Vec<&[f32]> = buffer.data.chunks_exact(frames_in).take(channels).collect();
    let guide = mono(&planes, frames_in);
    let weights: Vec<f32> = (0..window)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / window as f32).cos())
        .collect();
    let mut first_weights = weights.clone();
    first_weights[..hop].fill(1.0);

    let span = frames_out + window;
    let mut output = vec![0.0_f32; span * channels];
    let mut weight_sum = vec![0.0_f32; span];
    let mut previous: Option<usize> = None;
    for grain in 0.. {
        let at = grain * hop;
        if at >= frames_out {
            break;
        }
        // Late grains stay where the input still covers the rest of the
        // output, so the end plays at full level instead of running dry.
        let latest = frames_in.saturating_sub(window.min(frames_out - at));
        let nominal = ((grain as f64 * analysis_hop).round() as usize).min(latest);
        let start = match previous {
            None => nominal,
            Some(previous) => best_match(&guide, previous + hop, nominal, tolerance, hop, latest),
        };
        // Nothing plays under the first grain's rise, so it starts at full
        // level and keeps the attack.
        let weights = if grain == 0 { &first_weights } else { &weights };
        let covered = frames_in.saturating_sub(start).min(window);
        for (plane, out) in planes.iter().zip(output.chunks_exact_mut(span)) {
            let source = plane.get(start..).unwrap_or_default();
            for ((target, weight), sample) in
                out[at..at + window].iter_mut().zip(weights).zip(source)
            {
                *target += sample * weight;
            }
        }
        for (sum, weight) in weight_sum[at..at + covered].iter_mut().zip(weights) {
            *sum += weight;
        }
        previous = Some(start);
    }
    for out in output.chunks_exact_mut(span) {
        for (sample, sum) in out.iter_mut().zip(&weight_sum) {
            *sample /= sum.max(STRETCH_WEIGHT_FLOOR);
        }
    }
    let data: Vec<f32> = output
        .chunks_exact(span)
        .flat_map(|plane| plane[..frames_out].iter().copied())
        .collect();
    SampleBuffer {
        sample_rate: buffer.sample_rate,
        channels: buffer.channels,
        frames: frames_out,
        data: data.into_boxed_slice(),
    }
}

fn grain_length(sample_rate: u32) -> usize {
    let frames = (f64::from(sample_rate) * STRETCH_WINDOW_SECONDS) as usize;
    (frames.max(STRETCH_MIN_WINDOW) / 2) * 2
}

fn mono(planes: &[&[f32]], frames: usize) -> Vec<f32> {
    let scale = 1.0 / planes.len().max(1) as f32;
    (0..frames)
        .map(|frame| planes.iter().map(|plane| plane[frame]).sum::<f32>() * scale)
        .collect()
}

/// The start within `tolerance` of `nominal`, no later than `latest`, whose first `length` frames
/// look most like the frames at `natural`, the previous grain's continuation.
/// Audio past the end of `guide` counts as silence. Candidates are scored a
/// block at a time, which the compiler turns into vector code; each one's
/// products are still added in the same order, so the scores are the same.
pub(super) fn best_match(
    guide: &[f32],
    natural: usize,
    nominal: usize,
    tolerance: usize,
    length: usize,
    latest: usize,
) -> usize {
    let low = nominal.saturating_sub(tolerance);
    let high = (nominal + tolerance).min(latest).max(low);
    let mut best = (nominal, f32::NEG_INFINITY);
    let mut first = low;
    while first <= high {
        let mut scores = [0.0_f32; STRETCH_MATCH_BLOCK];
        for offset in (0..length).step_by(STRETCH_MATCH_STRIDE) {
            let Some(wanted) = guide.get(natural + offset) else {
                break;
            };
            let start = first + offset;
            if let Some(frames) = guide
                .get(start..start + STRETCH_MATCH_BLOCK)
                .and_then(<[f32]>::as_array::<STRETCH_MATCH_BLOCK>)
            {
                for (score, frame) in scores.iter_mut().zip(frames) {
                    *score += wanted * frame;
                }
            } else {
                let frames = guide.get(start..).unwrap_or_default();
                for (score, frame) in scores.iter_mut().zip(frames) {
                    *score += wanted * frame;
                }
            }
        }
        for (candidate, score) in (first..=high).zip(scores) {
            if score > best.1 {
                best = (candidate, score);
            }
        }
        first += STRETCH_MATCH_BLOCK;
    }
    best.0
}
