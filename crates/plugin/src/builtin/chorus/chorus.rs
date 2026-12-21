//! The chorus processor: two modulated delay voices per channel.

use super::config::*;
use crate::builtin::dsp::{DelayLine, Lfo, MS_PER_SECOND, SmoothedParam, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, hz_param, metered_effect_factory,
    ms_param, percent_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the chorus.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(CHORUS_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Chorus::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(CHORUS_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Chorus::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        percent_param(DEPTH, DEPTH_NAME, DEPTH_RANGE, DEPTH_DEFAULT),
        ms_param(DELAY, DELAY_NAME, DELAY_RANGE, DELAY_DEFAULT),
        percent_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

pub(super) struct Chorus {
    rate: f64,
    lfo_hz: f64,
    depth: f64,
    delay_ms: f64,
    spread: f32,
    mix: SmoothedParam,
    /// Centre delay and swing in frames.
    centre: f32,
    swing: f32,
    increment: f32,
    lfo: Lfo,
    lines: [DelayLine; CHANNELS],
}

impl Chorus {
    pub(super) fn new() -> Self {
        let mut chorus = Self {
            rate: DEFAULT_SAMPLE_RATE,
            lfo_hz: RATE_DEFAULT,
            depth: DEPTH_DEFAULT,
            delay_ms: DELAY_DEFAULT,
            spread: SPREAD_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            centre: 0.0,
            swing: 0.0,
            increment: 0.0,
            lfo: Lfo::default(),
            lines: [DelayLine::default(), DelayLine::default()],
        };
        chorus.update();
        chorus
    }

    fn update(&mut self) {
        let frames_per_ms = self.rate / MS_PER_SECOND;
        self.centre = (self.delay_ms * frames_per_ms) as f32;
        let swing_ms = (self.depth * MAX_SWING_MS)
            .min(self.delay_ms - 1.0)
            .max(0.0);
        self.swing = (swing_ms * frames_per_ms) as f32;
        self.increment = (self.lfo_hz / self.rate) as f32;
    }
}

impl Effect for Chorus {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.rate = sample_rate;
        let longest = DELAY_RANGE.1 + MAX_SWING_MS;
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
                let first = self.centre + self.swing * self.lfo.sine(offset);
                let second = self.centre + self.swing * self.lfo.sine(offset + VOICE_OFFSET);
                let wet = (line.read_frac(first) + line.read_frac(second)) * 0.5;
                let dry = inputs[channel][frame];
                line.push(dry);
                outputs[channel][frame] = dry * (1.0 - mix_now) + wet * mix_now;
            }
            self.lfo.advance(self.increment);
        }
        self.mix.advance(inputs[0].len());
    }
}
