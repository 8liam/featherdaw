//! The Cloud engine: sixteen modulated delay lines, each with an all-pass
//! and a damping filter, mixed through a Hadamard matrix that loses no
//! energy. Even lines feed the left output, odd lines the right.

use super::config::*;
use crate::builtin::dsp::{DelayLine, PhaseOffset, flush_denormal, ms_to_frames, phase_offset};
use crate::config::CHANNELS;

const LINES: usize = CLOUD_LINE_MS.len();

/// Loop state the lines of one frame share.
#[derive(Clone, Copy)]
pub(super) struct CloudFrame {
    /// Lowest damping coefficient, zero when frozen.
    pub(super) damping: f32,
    /// Share of the low band removed per pass, zero when off.
    pub(super) low_damping: f32,
    pub(super) low_coef: f32,
    /// All-pass gain of the lines.
    pub(super) diffusion: f32,
    /// LFO sine and cosine of the frame.
    pub(super) lfo: (f32, f32),
}

#[derive(Default)]
struct Line {
    line: DelayLine,
    allpass: DelayLine,
    /// Frames at size 0.5 and at the rate.
    base: usize,
    length: usize,
    allpass_length: usize,
    phase: PhaseOffset,
    filtered: f32,
    low: f32,
    gain: f32,
    input_gain: f32,
    /// Input polarity, so the lines start out of step.
    sign: f32,
}

impl Line {
    fn clear(&mut self) {
        self.line.clear();
        self.allpass.clear();
        self.filtered = 0.0;
        self.low = 0.0;
    }
}

#[derive(Default)]
pub(super) struct Cloud {
    lines: [Line; LINES],
    /// Line swing in frames.
    swing: f32,
}

impl Cloud {
    /// Allocates every line for the largest size. Allocates.
    pub(super) fn allocate(&mut self, rate: f64) {
        let room = ms_to_frames(CLOUD_SWING_ROOM_MS, rate) + 2;
        let count = LINES as f32;
        for (index, (line, (ms, allpass_ms))) in self
            .lines
            .iter_mut()
            .zip(CLOUD_LINE_MS.into_iter().zip(CLOUD_ALLPASS_MS))
            .enumerate()
        {
            line.base = ms_to_frames(ms / (SIZE_SCALE_MIN + SIZE_DEFAULT), rate).max(1);
            let capacity = (line.base as f64 * SIZE_SCALE_MAX).ceil() as usize + room;
            line.line.allocate(capacity);
            line.allpass_length = ms_to_frames(allpass_ms, rate).max(1);
            line.allpass.allocate(line.allpass_length + 1);
            line.phase = phase_offset(index as f32 / count);
            line.sign = if index % 4 < 2 { 1.0 } else { -1.0 };
            line.length = line.base;
        }
    }

    pub(super) fn clear(&mut self) {
        self.lines.iter_mut().for_each(Line::clear);
    }

    /// Sets the line lengths for `size_scale`, the per-line loss for
    /// `decay_seconds`, and the swing in frames. Frozen, the lines hold
    /// still, since a moving read would slowly lose the top end.
    pub(super) fn set(
        &mut self,
        size_scale: f64,
        decay_seconds: f64,
        rate: f64,
        freeze: bool,
        swing: f32,
    ) {
        let room = ms_to_frames(CLOUD_SWING_ROOM_MS, rate) as f32;
        self.swing = if freeze { 0.0 } else { swing.min(room) };
        for line in &mut self.lines {
            let longest = line
                .line
                .capacity()
                .saturating_sub(room as usize + 1)
                .max(1);
            line.length = ((line.base as f64 * size_scale).round() as usize).clamp(1, longest);
            if freeze {
                line.gain = 1.0;
                line.input_gain = 0.0;
                continue;
            }
            let loop_seconds = (line.length + line.allpass_length) as f64 / rate;
            let gain = 10.0_f64.powf(-3.0 * loop_seconds / decay_seconds);
            line.gain = gain as f32;
            line.input_gain = (1.0 - gain * gain).max(0.0).sqrt() as f32;
        }
    }

    /// One frame: the left and right inputs in, the left and right tails out.
    #[inline]
    pub(super) fn process(&mut self, input: [f32; CHANNELS], frame: CloudFrame) -> [f32; CHANNELS] {
        let mut out = [0.0_f32; CHANNELS];
        let mut fed = [0.0_f32; LINES];
        for (index, (line, fed)) in self.lines.iter_mut().zip(&mut fed).enumerate() {
            let swing = self.swing * 0.5 * (1.0 + line.phase.sine(frame.lfo));
            let delayed = line.line.read_frac(line.length as f32 - swing);
            out[index % CHANNELS] += delayed;
            let held = line.allpass.read(line.allpass_length);
            let stored = flush_denormal(delayed + held * frame.diffusion);
            line.allpass.push(stored);
            let diffused = held - stored * frame.diffusion;
            line.filtered =
                flush_denormal(diffused * (1.0 - frame.damping) + line.filtered * frame.damping);
            let mut kept = line.filtered;
            if frame.low_damping > 0.0 {
                line.low =
                    flush_denormal(line.low * frame.low_coef + kept * (1.0 - frame.low_coef));
                kept -= line.low * frame.low_damping;
            }
            *fed = kept * line.gain;
        }
        hadamard(&mut fed);
        for (index, (line, fed)) in self.lines.iter_mut().zip(fed).enumerate() {
            let entering = input[index % CHANNELS] * line.input_gain * line.sign;
            line.line.push(fed * CLOUD_MIX_SCALE + entering);
        }
        let norm = 1.0 / ((LINES / CHANNELS) as f32).sqrt();
        out.map(|sum| sum * norm)
    }
}

/// In-place fast Walsh-Hadamard transform, unscaled.
#[inline]
fn hadamard(values: &mut [f32; LINES]) {
    let mut span = 1;
    while span < LINES {
        for start in (0..LINES).step_by(span * 2) {
            for index in start..start + span {
                let (a, b) = (values[index], values[index + span]);
                values[index] = a + b;
                values[index + span] = a - b;
            }
        }
        span *= 2;
    }
}
