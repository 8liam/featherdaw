//! The amp after the voices: preamp drive, tone, tremolo or
//! autopan, and an optional chorus.

use super::config::*;
use super::params::*;
use super::voice::lowpass;
use crate::builtin::dsp::{DelayLine, ms_to_frames};
use crate::builtin::instrument::{Libm, Maths};

/// Settings read once per segment.
#[derive(Clone, Copy)]
pub(super) struct Amp {
    drive: f64,
    drive_norm: f64,
    drive_mix: f64,
    tone: f64,
    tremolo: f64,
    tremolo_step: f64,
    autopan: bool,
    chorus: f64,
    chorus_step: f64,
    chorus_centre: f64,
    chorus_swing: f64,
}

impl Amp {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64) -> Self {
        let drive = 10f64.powf(params[DRIVE] / 20.0);
        let frames_per_ms = rate * 0.001;
        Self {
            drive,
            drive_norm: 1.0 / drive.tanh(),
            drive_mix: (params[DRIVE] / MAX_DRIVE_DB).clamp(0.0, 1.0),
            tone: lowpass(params[TONE], rate),
            tremolo: params[TREMOLO],
            tremolo_step: params[TREMOLO_RATE] / rate,
            autopan: params[TREMOLO_MODE] >= AUTOPAN - 0.5,
            chorus: params[CHORUS],
            chorus_step: params[CHORUS_RATE] / rate,
            chorus_centre: CHORUS_DELAY_MS * frames_per_ms,
            chorus_swing: CHORUS_SWING_MS * frames_per_ms,
        }
    }
}

/// Left and right gain of the tremolo at `phase` cycles.
pub(super) fn tremolo_gains(depth: f64, autopan: bool, phase: f64) -> [f64; 2] {
    tremolo_gains_with::<Libm>(depth, autopan, phase)
}

/// [`tremolo_gains`] with the sine from `M`.
fn tremolo_gains_with<M: Maths>(depth: f64, autopan: bool, phase: f64) -> [f64; 2] {
    let swing = M::sine(phase);
    if autopan {
        [
            1.0 - depth * 0.5 * (1.0 + swing),
            1.0 - depth * 0.5 * (1.0 - swing),
        ]
    } else {
        let gain = 1.0 - depth * 0.5 * (1.0 - swing);
        [gain, gain]
    }
}

#[derive(Default)]
pub(super) struct AmpState {
    tone: [f64; 2],
    tremolo_phase: f64,
    chorus_phase: f64,
    lines: [DelayLine; 2],
}

impl AmpState {
    /// Allocates the chorus lines for `rate`.
    pub(super) fn prepare(&mut self, rate: f64) {
        let longest = ms_to_frames(CHORUS_DELAY_MS + CHORUS_SWING_MS, rate) + 4;
        for line in &mut self.lines {
            line.allocate(longest);
        }
        self.reset();
    }

    pub(super) fn reset(&mut self) {
        self.tone = [0.0; 2];
        self.tremolo_phase = 0.0;
        self.chorus_phase = 0.0;
        self.lines.iter_mut().for_each(DelayLine::clear);
    }

    /// One mono voice sum in, one stereo frame out, with sines and the
    /// drive curve from `M`.
    pub(super) fn next<M: Maths>(&mut self, amp: &Amp, input: f64) -> [f64; 2] {
        let driven = M::tanh(input * amp.drive) * amp.drive_norm;
        let mut signal = input + (driven - input) * amp.drive_mix;
        for state in &mut self.tone {
            *state += (signal - *state) * amp.tone;
            if state.abs() < FLUSH {
                *state = 0.0;
            }
            signal = *state;
        }
        let dry = signal;
        let gains = tremolo_gains_with::<M>(amp.tremolo, amp.autopan, self.tremolo_phase);
        self.tremolo_phase = (self.tremolo_phase + amp.tremolo_step).fract();
        let mut frame = [0.0; 2];
        for (channel, (line, out)) in self.lines.iter_mut().zip(&mut frame).enumerate() {
            let sweep = self.chorus_phase + CHORUS_SPREAD * channel as f64;
            let delay = amp.chorus_centre + amp.chorus_swing * M::sine(sweep);
            let wet = f64::from(line.read_frac(delay as f32));
            line.push(dry as f32);
            *out = (dry + amp.chorus * (wet - dry) * 0.5) * gains[channel];
        }
        self.chorus_phase = (self.chorus_phase + amp.chorus_step).fract();
        frame
    }
}
