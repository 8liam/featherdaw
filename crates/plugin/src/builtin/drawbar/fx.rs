//! After the bank: the vibrato and chorus scanner, the preamp with its tone
//! control, and the rotary speaker with a horn and a drum.

use super::config::*;
use super::manual::{SineTable, lowpass};
use super::params::*;
use crate::builtin::dsp::{DelayLine, ms_to_frames};

/// Settings read once per segment.
pub(super) struct Chain {
    scanner: usize,
    scan_step: f64,
    scan_centre: f64,
    scan_swing: f64,
    drive: f64,
    drive_norm: f64,
    drive_rest: f64,
    drive_mix: f64,
    dc: f64,
    tone: f64,
    pub(super) rotary: RotarySettings,
}

impl Chain {
    pub(super) fn new(params: &[f64; PARAM_COUNT], rate: f64) -> Self {
        let frames_per_ms = rate * 0.001;
        let scanner = (params[VIBRATO].round().max(0.0) as usize).min(VIBRATO_LABELS.len() - 1);
        let depth = if scanner == 0 {
            0.0
        } else {
            SCAN_SWING_MS[(scanner - 1) % SCAN_SWING_MS.len()]
        };
        let drive = 10f64.powf(params[DRIVE] / 20.0);
        let rest = DRIVE_BIAS.tanh();
        Self {
            scanner,
            scan_step: params[VIBRATO_RATE] / rate,
            scan_centre: SCAN_CENTRE_MS * frames_per_ms,
            scan_swing: depth * frames_per_ms,
            drive,
            drive_norm: 1.0 / (drive * (1.0 - rest * rest)),
            drive_rest: rest,
            drive_mix: (params[DRIVE] / MAX_DRIVE_DB).clamp(0.0, 1.0),
            dc: (-std::f64::consts::TAU * DC_HZ / rate).exp(),
            tone: lowpass(params[TONE], rate),
            rotary: RotarySettings::new(params, rate),
        }
    }
}

/// The rotary speaker's settings.
pub(super) struct RotarySettings {
    on: bool,
    rate: f64,
    horn: RotorSettings,
    drum: RotorSettings,
    /// Right microphone angle behind the left, in cycles.
    spread: f64,
    crossover: f64,
}

struct RotorSettings {
    target: f64,
    ramp_frames: f64,
    weight: f64,
    am: f64,
    centre: f64,
    swing: f64,
}

impl RotarySettings {
    fn new(params: &[f64; PARAM_COUNT], rate: f64) -> Self {
        let fast = params[SPEED] >= FAST - 0.5;
        let frames_per_ms = rate * 0.001;
        let pick = |slow: usize, quick: usize| params[if fast { quick } else { slow }];
        let balance = params[BALANCE];
        Self {
            on: params[ROTARY] >= 0.5,
            rate,
            horn: RotorSettings {
                target: pick(HORN_SLOW, HORN_FAST),
                ramp_frames: params[HORN_RAMP] * frames_per_ms,
                weight: 2.0 * balance,
                am: HORN_AM,
                centre: HORN_CENTRE_MS * frames_per_ms,
                swing: HORN_SWING_MS * frames_per_ms,
            },
            drum: RotorSettings {
                target: pick(DRUM_SLOW, DRUM_FAST),
                ramp_frames: params[DRUM_RAMP] * frames_per_ms,
                weight: 2.0 * (1.0 - balance),
                am: DRUM_AM,
                centre: DRUM_CENTRE_MS * frames_per_ms,
                swing: DRUM_SWING_MS * frames_per_ms,
            },
            spread: params[SPREAD] * 0.5,
            crossover: lowpass(CROSSOVER_HZ, rate),
        }
    }
}

#[derive(Default)]
pub(super) struct Rotor {
    /// Angle in cycles.
    angle: f64,
    /// Speed in turns per second.
    pub(super) speed: f64,
    line: DelayLine,
}

impl Rotor {
    /// Moves the speed toward its target over `frames`: speeding up takes
    /// the ramp time, slowing down a little longer.
    fn ramp(&mut self, settings: &RotorSettings, frames: usize) {
        let ramp = if settings.target > self.speed {
            settings.ramp_frames
        } else {
            settings.ramp_frames * BRAKE_RATIO
        };
        let coef = 1.0 - (-(frames as f64) / ramp.max(1.0)).exp();
        self.speed += (settings.target - self.speed) * coef;
    }

    /// Both microphones' take of `input` through this rotor.
    fn next(
        &mut self,
        settings: &RotorSettings,
        spread: f64,
        rate: f64,
        table: &SineTable,
        input: f64,
    ) -> [f64; 2] {
        let mut out = [0.0; 2];
        for (mic, out) in out.iter_mut().enumerate() {
            let angle = (self.angle + spread * mic as f64).fract();
            let delay = settings.centre + settings.swing * table.at(angle);
            let gain = 1.0 - settings.am * 0.5 * (1.0 - table.cos(angle));
            *out = settings.weight * gain * f64::from(self.line.read_frac(delay as f32));
        }
        self.line.push(input as f32);
        self.angle = (self.angle + self.speed / rate).fract();
        out
    }
}

#[derive(Default)]
pub(super) struct ChainState {
    scan_line: DelayLine,
    scan_phase: f64,
    dc_in: f64,
    dc_out: f64,
    tone: [f64; 2],
    split: [f64; 2],
    pub(super) horn: Rotor,
    pub(super) drum: Rotor,
}

impl ChainState {
    /// Allocates the delay lines for `rate`.
    pub(super) fn prepare(&mut self, rate: f64) {
        let scan = SCAN_CENTRE_MS + SCAN_SWING_MS[SCAN_SWING_MS.len() - 1];
        self.scan_line.allocate(ms_to_frames(scan, rate) + 4);
        self.horn
            .line
            .allocate(ms_to_frames(HORN_CENTRE_MS + HORN_SWING_MS, rate) + 4);
        self.drum
            .line
            .allocate(ms_to_frames(DRUM_CENTRE_MS + DRUM_SWING_MS, rate) + 4);
    }

    /// Clears the signal state and sets the rotors to their speeds in
    /// `params`, without a ramp.
    pub(super) fn reset(&mut self, params: &[f64; PARAM_COUNT]) {
        self.scan_line.clear();
        self.horn.line.clear();
        self.drum.line.clear();
        self.scan_phase = 0.0;
        self.dc_in = 0.0;
        self.dc_out = 0.0;
        self.tone = [0.0; 2];
        self.split = [0.0; 2];
        let fast = params[SPEED] >= FAST - 0.5;
        self.horn.speed = params[if fast { HORN_FAST } else { HORN_SLOW }];
        self.drum.speed = params[if fast { DRUM_FAST } else { DRUM_SLOW }];
    }

    /// Moves both rotors' speeds on by `frames`.
    pub(super) fn ramp(&mut self, chain: &Chain, frames: usize) {
        self.horn.ramp(&chain.rotary.horn, frames);
        self.drum.ramp(&chain.rotary.drum, frames);
    }

    /// One mono bank sample in, one stereo frame out.
    pub(super) fn next(&mut self, chain: &Chain, table: &SineTable, input: f64) -> [f64; 2] {
        let mut signal = input;
        if chain.scanner > 0 {
            let delay = chain.scan_centre + chain.scan_swing * table.at(self.scan_phase);
            let wet = f64::from(self.scan_line.read_frac(delay as f32));
            self.scan_line.push(signal as f32);
            self.scan_phase = (self.scan_phase + chain.scan_step).fract();
            signal = if chain.scanner >= FIRST_CHORUS {
                0.5 * (signal + wet)
            } else {
                wet
            };
        }
        if chain.drive_mix > 0.0 {
            let driven =
                ((signal * chain.drive + DRIVE_BIAS).tanh() - chain.drive_rest) * chain.drive_norm;
            let mixed = signal + (driven - signal) * chain.drive_mix;
            let blocked = mixed - self.dc_in + chain.dc * self.dc_out;
            self.dc_in = mixed;
            self.dc_out = blocked;
            signal = blocked;
        }
        for state in &mut self.tone {
            *state += (signal - *state) * chain.tone;
            signal = *state;
        }
        let rotary = &chain.rotary;
        let frame = if rotary.on {
            for state in &mut self.split {
                *state += (signal - *state) * rotary.crossover;
            }
            let low = self.split[1];
            let horn = self.horn.next(
                &rotary.horn,
                rotary.spread,
                rotary.rate,
                table,
                signal - low,
            );
            let drum = self
                .drum
                .next(&rotary.drum, rotary.spread, rotary.rate, table, low);
            [horn[0] + drum[0], horn[1] + drum[1]]
        } else {
            [signal, signal]
        };
        for value in self
            .tone
            .iter_mut()
            .chain(&mut self.split)
            .chain([&mut self.dc_out])
        {
            if value.abs() < FLUSH {
                *value = 0.0;
            }
        }
        frame
    }
}
