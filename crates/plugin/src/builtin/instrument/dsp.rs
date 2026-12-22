use std::f64::consts::{PI, TAU};

pub(in crate::builtin) const DEFAULT_RATE: f64 = 48_000.0;

pub(in crate::builtin) fn ratio(semitones: f64) -> f64 {
    (semitones / 12.0).exp2()
}

/// A -1.0 to 1.0 pitch bend in semitones, over the default bend range.
pub(in crate::builtin) fn bend_semitones(value: f32) -> f64 {
    f64::from(value.clamp(-1.0, 1.0)) * crate::config::PITCH_BEND_RANGE_SEMITONES
}

/// A -1.0 to 1.0 pitch bend as a frequency ratio.
pub(in crate::builtin) fn bend_ratio(value: f32) -> f64 {
    ratio(bend_semitones(value))
}

/// A note's fine pitch in cents as a frequency ratio; exactly 1.0 at 0.0.
pub(in crate::builtin) fn cents_ratio(cents: f32) -> f64 {
    ratio(f64::from(cents) / crate::config::CENTS_PER_SEMITONE)
}

pub(in crate::builtin) fn hz(key: f64) -> f64 {
    440.0 * ratio(key - 69.0)
}

/// Exponential decay coefficient for a drop of 60 dB in the given duration.
pub(in crate::builtin) fn decay(ms: f64, rate: f64) -> f64 {
    0.001_f64.powf(1.0 / (ms * 0.001 * rate).max(1.0))
}

pub(in crate::builtin) fn output(sample: f64) -> f32 {
    (sample / (1.0 + sample.abs())) as f32
}

pub(in crate::builtin) fn sine(phase: f64) -> f64 {
    (phase * TAU).sin()
}

/// Band-limits the jump of a saw or square wave at phase `t` (polyBLEP).
pub(in crate::builtin) fn blep(phase: f64, step: f64) -> f64 {
    if phase < step {
        let x = phase / step;
        x + x - x * x - 1.0
    } else if phase > 1.0 - step {
        let x = (phase - 1.0) / step;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Integrated PolyBLEP for the slope discontinuities in a triangle wave.
pub(in crate::builtin) fn blamp(phase: f64, step: f64) -> f64 {
    if phase < step {
        (1.0 - phase / step).powi(3) * step / 3.0
    } else if phase > 1.0 - step {
        (1.0 + (phase - 1.0) / step).powi(3) * step / 3.0
    } else {
        0.0
    }
}

pub(in crate::builtin) fn oscillator(wave: usize, phase: f64, step: f64, noise: &mut Noise) -> f64 {
    match wave {
        0 => sine(phase),
        1 => {
            let half = (phase + 0.5).fract();
            1.0 - 4.0 * (phase - 0.5).abs() + 4.0 * (blamp(phase, step) - blamp(half, step))
        }
        2 => 2.0 * phase - 1.0 - blep(phase, step),
        3 => {
            let raw = if phase < 0.5 { 1.0 } else { -1.0 };
            raw + blep(phase, step) - blep((phase + 0.5).fract(), step)
        }
        _ => noise.next(),
    }
}

#[derive(Clone, Copy)]
pub(in crate::builtin) struct Noise(u32);

impl Default for Noise {
    fn default() -> Self {
        Self(0xb3ef_4a89)
    }
}

impl Noise {
    pub(in crate::builtin) fn seeded(seed: u32) -> Self {
        Self(seed ^ 0xb3ef_4a89)
    }

    pub(in crate::builtin) fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) * (2.0 / f64::from(u32::MAX)) - 1.0
    }
}

#[derive(Clone, Copy)]
pub(in crate::builtin) struct Filter {
    a1: f64,
    a2: f64,
    a3: f64,
    damping: f64,
}

impl Filter {
    pub(in crate::builtin) fn new(cutoff: f64, damping: f64, rate: f64) -> Self {
        let g = (PI * cutoff.clamp(0.0, rate * 0.45) / rate).tan();
        let a1 = 1.0 / (1.0 + g * (g + damping));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            damping,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::builtin) struct FilterState {
    low: f64,
    band: f64,
}

impl FilterState {
    /// Zeroes state that has decayed below `floor`, so it never goes denormal.
    pub(in crate::builtin) fn flush(&mut self, floor: f64) {
        if self.low.abs() < floor {
            self.low = 0.0;
        }
        if self.band.abs() < floor {
            self.band = 0.0;
        }
    }

    pub(in crate::builtin) fn next(&mut self, input: f64, filter: Filter, mode: usize) -> f64 {
        let drive = input - self.low;
        let band = filter.a1 * self.band + filter.a2 * drive;
        let low = self.low + filter.a2 * self.band + filter.a3 * drive;
        self.band = 2.0 * band - self.band;
        self.low = 2.0 * low - self.low;
        match mode {
            1 => input - filter.damping * band - low,
            2 => band,
            _ => low,
        }
    }
}
