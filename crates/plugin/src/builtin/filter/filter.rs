//! The filter processor: a trapezoidal state-variable filter.

use super::config::*;
use crate::builtin::dsp::{MAX_FREQ_RATIO, PI, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, hz_param, percent_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the filter.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(FILTER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Filter::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::choice(MODE, MODE_NAME, &MODE_LABELS, LOW_PASS as usize),
        hz_param(CUTOFF, CUTOFF_NAME, CUTOFF_RANGE, CUTOFF_DEFAULT),
        percent_param(
            RESONANCE,
            RESONANCE_NAME,
            RESONANCE_RANGE,
            RESONANCE_DEFAULT,
        ),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
    ]
}

pub(super) struct Filter {
    rate: f64,
    mode: u32,
    cutoff: f64,
    resonance: f64,
    drive_db: f32,
    drive: f32,
    // Coefficients.
    damping: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    // Per-channel integrator states.
    state: [[f32; 2]; CHANNELS],
}

impl Filter {
    pub(super) fn new() -> Self {
        let mut filter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            mode: LOW_PASS,
            cutoff: CUTOFF_DEFAULT,
            resonance: RESONANCE_DEFAULT,
            drive_db: DRIVE_DEFAULT as f32,
            drive: 1.0,
            damping: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            state: [[0.0; 2]; CHANNELS],
        };
        filter.update();
        filter
    }

    fn update(&mut self) {
        let cutoff = self.cutoff.min(self.rate * MAX_FREQ_RATIO);
        let g = (PI * cutoff / self.rate).tan() as f32;
        let resonance = self.resonance as f32;
        self.damping = DAMPING_MAX - resonance * (DAMPING_MAX - DAMPING_MIN);
        self.a1 = 1.0 / (1.0 + g * (g + self.damping));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
        self.drive = db_to_lin(self.drive_db);
    }

    /// Tanh drive that fades in over the first decibel, so zero is clean.
    #[inline]
    fn saturate(&self, sample: f32) -> f32 {
        if self.drive_db <= 0.0 {
            return sample;
        }
        let shaped = (sample * self.drive).tanh() / self.drive;
        let amount = (self.drive_db / DRIVE_FADE_DB).min(1.0);
        sample + (shaped - sample) * amount
    }
}

impl Effect for Filter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.state = [[0.0; 2]; CHANNELS];
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            MODE => self.mode = value.clamp(0.0, f64::from(NOTCH)).round() as u32,
            CUTOFF => self.cutoff = value.clamp(CUTOFF_RANGE.0, CUTOFF_RANGE.1),
            RESONANCE => self.resonance = value.clamp(RESONANCE_RANGE.0, RESONANCE_RANGE.1),
            DRIVE => self.drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1) as f32,
            _ => return,
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        for (channel, (input, output)) in inputs.into_iter().zip(outputs).enumerate() {
            let [mut ic1, mut ic2] = self.state[channel];
            for (dry, out) in input.iter().zip(output.iter_mut()) {
                let v0 = self.saturate(*dry);
                let v3 = v0 - ic2;
                let v1 = self.a1 * ic1 + self.a2 * v3;
                let v2 = ic2 + self.a2 * ic1 + self.a3 * v3;
                ic1 = 2.0 * v1 - ic1;
                ic2 = 2.0 * v2 - ic2;
                *out = match self.mode {
                    LOW_PASS => v2,
                    HIGH_PASS => v0 - self.damping * v1 - v2,
                    BAND_PASS => self.damping * v1,
                    _ => v0 - self.damping * v1,
                };
            }
            self.state[channel] = [ic1, ic2];
        }
    }
}
