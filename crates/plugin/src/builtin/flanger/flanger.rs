//! The flanger processor.

use super::config::*;
use crate::builtin::dsp::{
    DelayLine, Lfo, MS_PER_SECOND, SmoothedParam, flush_denormal, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, hz_param, metered_effect_factory,
    ms_param, percent_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the flanger.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(FLANGER_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Flanger::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(FLANGER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Flanger::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        ms_param(DELAY, DELAY_NAME, DELAY_RANGE, DELAY_DEFAULT),
        percent_param(FEEDBACK, FEEDBACK_NAME, FEEDBACK_RANGE, FEEDBACK_DEFAULT),
        percent_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

pub(super) struct Flanger {
    rate: f64,
    lfo_hz: f64,
    depth: f64,
    delay_ms: f64,
    feedback: f32,
    spread: f32,
    mix: SmoothedParam,
    centre: f32,
    swing: f32,
    increment: f32,
    lfo: Lfo,
    lines: [DelayLine; CHANNELS],
}

impl Flanger {
    pub(super) fn new() -> Self {
        let mut flanger = Self {
            rate: DEFAULT_SAMPLE_RATE,
            lfo_hz: RATE_DEFAULT,
            depth: DEPTH_DEFAULT,
            delay_ms: DELAY_DEFAULT,
            feedback: FEEDBACK_DEFAULT as f32,
            spread: SPREAD_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            centre: 0.0,
            swing: 0.0,
            increment: 0.0,
            lfo: Lfo::default(),
            lines: [DelayLine::default(), DelayLine::default()],
        };
        flanger.update();
        flanger
    }

    fn update(&mut self) {
        let frames = (self.delay_ms * self.rate / MS_PER_SECOND) as f32;
        self.centre = frames;
        self.swing = frames * (self.depth * MAX_SWEEP) as f32;
        self.increment = (self.lfo_hz / self.rate) as f32;
    }
}

impl Effect for Flanger {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.rate = sample_rate;
        let longest = DELAY_RANGE.1 * (1.0 + MAX_SWEEP);
        self.lines
            .iter_mut()
            .for_each(|line| line.allocate(ms_to_frames(longest, sample_rate) + 4));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lfo.reset();
        self.lines.iter_mut().for_each(DelayLine::clear);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            RATE => self.lfo_hz = value.clamp(RATE_RANGE.0, RATE_RANGE.1),
            DEPTH => self.depth = value.clamp(DEPTH_RANGE.0, DEPTH_RANGE.1),
            DELAY => self.delay_ms = value.clamp(DELAY_RANGE.0, DELAY_RANGE.1),
            FEEDBACK => self.feedback = value.clamp(FEEDBACK_RANGE.0, FEEDBACK_RANGE.1) as f32,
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
            for (channel, line) in self.lines.iter_mut().enumerate() {
                let offset = if channel == 0 { 0.0 } else { channel_offset };
                let delay = self.centre + self.swing * self.lfo.sine(offset);
                let wet = line.read_frac(delay);
                let dry = inputs[channel][frame];
                line.push(flush_denormal(dry + wet * self.feedback));
                outputs[channel][frame] = dry * (1.0 - mix_now) + wet * mix_now;
            }
            self.lfo.advance(self.increment);
        }
        self.mix.advance(inputs[0].len());
    }
}
