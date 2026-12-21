//! The phaser processor: first-order all-pass stages swept by an LFO.

use super::config::*;
use crate::builtin::dsp::{Lfo, PI, SmoothedParam, flush_denormal};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, hz_param, metered_effect_factory,
    percent_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the phaser.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(PHASER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Phaser::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(PHASER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Phaser::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        hz_param(CENTRE, CENTRE_NAME, CENTRE_RANGE, CENTRE_DEFAULT),
        percent_param(FEEDBACK, FEEDBACK_NAME, FEEDBACK_RANGE, FEEDBACK_DEFAULT),
        ParamDescriptor::choice(STAGES, STAGES_NAME, &STAGE_LABELS, STAGES_DEFAULT),
        percent_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

#[derive(Clone, Copy, Default)]
struct Chain {
    states: [f32; MAX_STAGES],
    last: f32,
}

pub(super) struct Phaser {
    rate: f64,
    lfo_hz: f64,
    depth: f32,
    centre: f64,
    feedback: f32,
    stages: usize,
    spread: f32,
    mix: SmoothedParam,
    increment: f32,
    lfo: Lfo,
    chains: [Chain; CHANNELS],
}

impl Phaser {
    pub(super) fn new() -> Self {
        let mut phaser = Self {
            rate: DEFAULT_SAMPLE_RATE,
            lfo_hz: RATE_DEFAULT,
            depth: DEPTH_DEFAULT as f32,
            centre: CENTRE_DEFAULT,
            feedback: FEEDBACK_DEFAULT as f32,
            stages: STAGE_COUNTS[STAGES_DEFAULT],
            spread: SPREAD_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            increment: 0.0,
            lfo: Lfo::default(),
            chains: [Chain::default(); CHANNELS],
        };
        phaser.update();
        phaser
    }

    fn update(&mut self) {
        self.increment = (self.lfo_hz / self.rate) as f32;
    }

    /// All-pass coefficient for the swept frequency.
    #[inline]
    fn coefficient(&self, sweep: f32) -> f32 {
        let octaves = sweep * self.depth * MAX_SWEEP_OCTAVES;
        let freq = (self.centre * f64::from(octaves).exp2()).clamp(20.0, self.rate * 0.45);
        let t = (PI * freq / self.rate).tan() as f32;
        (t - 1.0) / (t + 1.0)
    }
}

impl Effect for Phaser {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lfo.reset();
        self.chains = [Chain::default(); CHANNELS];
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            RATE => self.lfo_hz = value.clamp(RATE_RANGE.0, RATE_RANGE.1),
            DEPTH => self.depth = value.clamp(DEPTH_RANGE.0, DEPTH_RANGE.1) as f32,
            CENTRE => self.centre = value.clamp(CENTRE_RANGE.0, CENTRE_RANGE.1),
            FEEDBACK => self.feedback = value.clamp(FEEDBACK_RANGE.0, FEEDBACK_RANGE.1) as f32,
            STAGES => {
                let index = value.round().clamp(0.0, (STAGE_COUNTS.len() - 1) as f64);
                self.stages = STAGE_COUNTS[index as usize];
            }
            SPREAD => self.spread = value.clamp(SPREAD_RANGE.0, SPREAD_RANGE.1) as f32,
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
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
        let channel_offset = self.spread * SPREAD_CYCLES;
        for frame in 0..inputs[0].len() {
            let mix_now = self.mix.peek(frame);
            for channel in 0..CHANNELS {
                let offset = if channel == 0 { 0.0 } else { channel_offset };
                let a = self.coefficient(self.lfo.sine(offset));
                let chain = &mut self.chains[channel];
                let dry = inputs[channel][frame];
                let mut signal = dry + chain.last * self.feedback;
                for state in &mut chain.states[..self.stages] {
                    let output = a * signal + *state;
                    *state = flush_denormal(signal - a * output);
                    signal = output;
                }
                chain.last = flush_denormal(signal);
                outputs[channel][frame] = dry * (1.0 - mix_now) + signal * mix_now;
            }
            self.lfo.advance(self.increment);
        }
        self.mix.advance(inputs[0].len());
    }
}
