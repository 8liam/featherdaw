//! The transient shaper. Four followers track the linked stereo peak envelope:
//! while a fast-rising one sits above a slow-rising one a sound is starting,
//! and while a slow-falling one sits above a fast-falling one it is ringing
//! out. Each gap, scaled by the sensitivity, sets how much of the attack or
//! sustain gain applies. No lookahead, so no latency.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, db_to_lin, lin_to_db, time_coef};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, percent_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the transient shaper.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(TRANSIENT_ID, NAME, params, || {
        Box::new(EffectProcessor::new(TransientShaper::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        db_param(SUSTAIN, SUSTAIN_NAME, SUSTAIN_RANGE, SUSTAIN_DEFAULT),
        percent_param(
            SENSITIVITY,
            SENSITIVITY_NAME,
            SENSITIVITY_RANGE,
            SENSITIVITY_DEFAULT,
        ),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
    ]
}

/// A peak follower with separate rise and fall coefficients.
#[derive(Clone, Copy, Default)]
struct Follower {
    rise: f32,
    fall: f32,
    level: f32,
}

impl Follower {
    fn set(&mut self, rise_ms: f64, fall_ms: f64, rate: f64) {
        self.rise = time_coef(rise_ms, rate);
        self.fall = time_coef(fall_ms, rate);
    }

    #[inline]
    fn follow(&mut self, input: f32) -> f32 {
        let coef = if input > self.level {
            self.rise
        } else {
            self.fall
        };
        self.level = input + (self.level - input) * coef;
        self.level
    }
}

pub(super) struct TransientShaper {
    attack_db: f32,
    sustain_db: f32,
    /// dB gap between followers that gives the full gain change.
    range_db: f32,
    output: SmoothedParam,
    envelope: Follower,
    fast_rise: Follower,
    slow_rise: Follower,
    fast_fall: Follower,
    slow_fall: Follower,
}

impl TransientShaper {
    pub(super) fn new() -> Self {
        let mut shaper = Self {
            attack_db: ATTACK_DEFAULT as f32,
            sustain_db: SUSTAIN_DEFAULT as f32,
            range_db: 0.0,
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            envelope: Follower::default(),
            fast_rise: Follower::default(),
            slow_rise: Follower::default(),
            fast_fall: Follower::default(),
            slow_fall: Follower::default(),
        };
        shaper.set_sensitivity(SENSITIVITY_DEFAULT);
        shaper.set_rate(DEFAULT_SAMPLE_RATE);
        shaper
    }

    fn set_rate(&mut self, rate: f64) {
        self.envelope.rise = 0.0;
        self.envelope.fall = time_coef(ENVELOPE_RELEASE_MS, rate);
        self.fast_rise.set(FAST_MS, FALL_MS, rate);
        self.slow_rise.set(SLOW_RISE_MS, FALL_MS, rate);
        self.fast_fall.set(FAST_MS, FALL_MS, rate);
        self.slow_fall.set(FAST_MS, SLOW_FALL_MS, rate);
    }

    fn set_sensitivity(&mut self, sensitivity: f64) {
        let sensitivity = sensitivity.clamp(SENSITIVITY_RANGE.0, SENSITIVITY_RANGE.1) as f32;
        self.range_db = RANGE_AT_LOW_SENSITIVITY_DB
            + (RANGE_AT_HIGH_SENSITIVITY_DB - RANGE_AT_LOW_SENSITIVITY_DB) * sensitivity;
    }

    /// Share of the gain change, 0 to 1, for a gap of `gap_db`.
    #[inline]
    fn share(&self, gap_db: f32) -> f32 {
        (gap_db / self.range_db).clamp(0.0, 1.0)
    }
}

impl Effect for TransientShaper {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.set_rate(sample_rate);
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.reset();
    }

    fn reset(&mut self) {
        for follower in [
            &mut self.envelope,
            &mut self.fast_rise,
            &mut self.slow_rise,
            &mut self.fast_fall,
            &mut self.slow_fall,
        ] {
            follower.level = 0.0;
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        match id {
            ATTACK => self.attack_db = value.clamp(ATTACK_RANGE.0, ATTACK_RANGE.1) as f32,
            SUSTAIN => self.sustain_db = value.clamp(SUSTAIN_RANGE.0, SUSTAIN_RANGE.1) as f32,
            SENSITIVITY => self.set_sensitivity(value),
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let level = self.envelope.follow(left.abs().max(right.abs()));
            let fast_rise = lin_to_db(self.fast_rise.follow(level));
            let slow_rise = lin_to_db(self.slow_rise.follow(level));
            let fast_fall = lin_to_db(self.fast_fall.follow(level));
            let slow_fall = lin_to_db(self.slow_fall.follow(level));
            let change_db = if slow_fall < GATE_DB {
                0.0
            } else {
                self.attack_db * self.share(fast_rise - slow_rise)
                    + self.sustain_db * self.share(slow_fall - fast_fall)
            };
            let gain = db_to_lin(change_db) * self.output.peek(frame);
            out_left[frame] = left * gain;
            out_right[frame] = right * gain;
        }
        self.output.advance(in_left.len());
    }
}
