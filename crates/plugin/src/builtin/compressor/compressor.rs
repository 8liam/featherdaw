//! The compressor processor.

use super::config::*;
use crate::builtin::dsp::{
    DelayLine, SmoothedParam, db_to_lin, lin_to_db, ms_to_frames, time_coef,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, metered_effect_factory,
    ms_linear_param, ms_param, number_param,
};
use crate::builtin::effect::{detector_level, is_external};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the compressor.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(COMPRESSOR_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Compressor::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(COMPRESSOR_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Compressor::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(
            THRESHOLD,
            THRESHOLD_NAME,
            THRESHOLD_RANGE,
            THRESHOLD_DEFAULT,
        ),
        number_param(RATIO, RATIO_NAME, RATIO_RANGE, RATIO_DEFAULT),
        ms_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        db_param(KNEE, KNEE_NAME, KNEE_RANGE, KNEE_DEFAULT),
        db_param(MAKEUP, MAKEUP_NAME, MAKEUP_RANGE, MAKEUP_DEFAULT),
        ms_linear_param(
            LOOKAHEAD,
            LOOKAHEAD_NAME,
            LOOKAHEAD_RANGE,
            LOOKAHEAD_DEFAULT,
        ),
        ParamDescriptor::choice(SIDECHAIN, SIDECHAIN_NAME, SIDECHAIN_LABELS, 0),
    ]
}

pub(super) struct Compressor {
    rate: f64,
    threshold: f32,
    ratio: f32,
    attack_ms: f64,
    release_ms: f64,
    attack: f32,
    release: f32,
    knee: f32,
    makeup: SmoothedParam,
    lookahead_ms: f64,
    lookahead: usize,
    /// Whether the detector listens to the sidechain input.
    external: bool,
    /// Linked level follower, linear.
    envelope: f32,
    lines: [DelayLine; CHANNELS],
    /// Most gain reduction since the meter last read it, in dB.
    deepest_db: f32,
}

impl Compressor {
    pub(super) fn new() -> Self {
        let mut compressor = Self {
            rate: DEFAULT_SAMPLE_RATE,
            threshold: THRESHOLD_DEFAULT as f32,
            ratio: RATIO_DEFAULT as f32,
            attack_ms: ATTACK_DEFAULT,
            release_ms: RELEASE_DEFAULT,
            attack: 0.0,
            release: 0.0,
            knee: KNEE_DEFAULT as f32,
            makeup: SmoothedParam::new(db_to_lin(MAKEUP_DEFAULT as f32)),
            lookahead_ms: LOOKAHEAD_DEFAULT,
            lookahead: 0,
            external: false,
            envelope: 0.0,
            lines: [DelayLine::default(), DelayLine::default()],
            deepest_db: 0.0,
        };
        compressor.update();
        compressor
    }

    fn update(&mut self) {
        self.attack = time_coef(self.attack_ms, self.rate);
        self.release = time_coef(self.release_ms, self.rate);
        let wanted = ms_to_frames(self.lookahead_ms, self.rate);
        self.lookahead = wanted.min(self.lines[0].capacity().saturating_sub(1));
    }

    /// Output level in dB for an input level in dB (the static curve).
    fn curve(&self, level: f32) -> f32 {
        let over = level - self.threshold;
        let slope = 1.0 / self.ratio - 1.0;
        if 2.0 * over < -self.knee {
            level
        } else if 2.0 * over.abs() <= self.knee {
            let edge = over + self.knee / 2.0;
            level + slope * edge * edge / (2.0 * self.knee)
        } else {
            level + slope * over
        }
    }
}

impl Effect for Compressor {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.makeup.set_rate(sample_rate);
        self.makeup.snap();
        self.rate = sample_rate;
        let frames = ms_to_frames(LOOKAHEAD_RANGE.1, sample_rate) + 2;
        self.lines.iter_mut().for_each(|line| line.allocate(frames));
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
        self.lines.iter_mut().for_each(DelayLine::clear);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            THRESHOLD => {
                self.threshold = value.clamp(THRESHOLD_RANGE.0, THRESHOLD_RANGE.1) as f32;
            }
            RATIO => self.ratio = value.clamp(RATIO_RANGE.0, RATIO_RANGE.1) as f32,
            ATTACK => self.attack_ms = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1),
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            KNEE => self.knee = value.clamp(KNEE_RANGE.0, KNEE_RANGE.1) as f32,
            MAKEUP => {
                self.makeup
                    .set(db_to_lin(value.clamp(MAKEUP_RANGE.0, MAKEUP_RANGE.1) as f32));
            }
            LOOKAHEAD => {
                self.lookahead_ms = value.clamp(LOOKAHEAD_RANGE.0, LOOKAHEAD_RANGE.1);
            }
            SIDECHAIN => self.external = is_external(value, SIDECHAIN_EXTERNAL),
            _ => return,
        }
        self.update();
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    ) {
        self.render_keyed(inputs, outputs, None, transport);
    }

    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        sidechain: Option<[&[f32]; CHANNELS]>,
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let level = detector_level(self.external, sidechain, frame, *left, *right);
            let coef = if level > self.envelope {
                self.attack
            } else {
                self.release
            };
            self.envelope = level + (self.envelope - level) * coef;
            let level_db = lin_to_db(self.envelope);
            let change_db = self.curve(level_db) - level_db;
            self.deepest_db = self.deepest_db.max(-change_db);
            let gain = db_to_lin(change_db) * self.makeup.peek(frame);
            let (mut wet_left, mut wet_right) = (*left, *right);
            if self.lookahead > 0 {
                self.lines[0].push(*left);
                self.lines[1].push(*right);
                wet_left = self.lines[0].read(self.lookahead + 1);
                wet_right = self.lines[1].read(self.lookahead + 1);
            }
            out_left[frame] = wet_left * gain;
            out_right[frame] = wet_right * gain;
        }
        self.makeup.advance(in_left.len());
    }

    fn sidechain_input(&self) -> bool {
        true
    }

    fn take_reduction_db(&mut self) -> f32 {
        std::mem::take(&mut self.deepest_db)
    }

    fn latency(&self) -> u32 {
        self.lookahead as u32
    }
}
