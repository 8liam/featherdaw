//! The transient shaper. Four followers track the linked stereo peak envelope:
//! while a fast-rising one sits above a slow-rising one a sound is starting,
//! and while a slow-falling one sits above a fast-falling one it is ringing
//! out. Each gap, scaled by the sensitivity, sets how much of the attack or
//! sustain gain applies. No lookahead, so no latency.

use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, SmoothedParam, db_to_lin, lin_to_db, saturate, time_coef,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, metered_effect_factory,
    percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(TRANSIENT_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(TransientShaper::new(), meter))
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
        hz_param(SPLIT, SPLIT_NAME, SPLIT_RANGE, SPLIT_DEFAULT),
        ParamDescriptor::choice(BAND, BAND_NAME, &BAND_LABELS, BAND_FULL),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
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

/// A Linkwitz-Riley low-pass (two Butterworth stages) for one channel.
#[derive(Clone, Copy)]
struct Splitter {
    stages: [Biquad; 2],
}

impl Splitter {
    const fn new() -> Self {
        Self {
            stages: [Biquad::new(), Biquad::new()],
        }
    }

    #[inline]
    fn low(&mut self, input: f32) -> f32 {
        let [first, second] = &mut self.stages;
        second.process(first.process(input))
    }
}

pub(super) struct TransientShaper {
    rate: f64,
    split_hz: f64,
    band: usize,
    splitters: [Splitter; CHANNELS],
    drive_db: f32,
    drive: f32,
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
            rate: DEFAULT_SAMPLE_RATE,
            split_hz: SPLIT_DEFAULT,
            band: BAND_FULL,
            splitters: [Splitter::new(); CHANNELS],
            drive_db: DRIVE_DEFAULT as f32,
            drive: 1.0,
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
        self.rate = rate;
        self.update_split();
        self.envelope.rise = 0.0;
        self.envelope.fall = time_coef(ENVELOPE_RELEASE_MS, rate);
        self.fast_rise.set(FAST_MS, FALL_MS, rate);
        self.slow_rise.set(SLOW_RISE_MS, FALL_MS, rate);
        self.fast_fall.set(FAST_MS, FALL_MS, rate);
        self.slow_fall.set(FAST_MS, SLOW_FALL_MS, rate);
    }

    fn update_split(&mut self) {
        let coeffs = Coeffs::butterworth_low_pass(self.split_hz, self.rate);
        for splitter in &mut self.splitters {
            splitter
                .stages
                .iter_mut()
                .for_each(|stage| stage.set(coeffs));
        }
    }

    /// The gain change, in dB, for a detector level.
    #[inline]
    fn change_db(&mut self, detected: f32) -> f32 {
        let level = self.envelope.follow(detected);
        let fast_rise = lin_to_db(self.fast_rise.follow(level));
        let slow_rise = lin_to_db(self.slow_rise.follow(level));
        let fast_fall = lin_to_db(self.fast_fall.follow(level));
        let slow_fall = lin_to_db(self.slow_fall.follow(level));
        if slow_fall < GATE_DB {
            0.0
        } else {
            self.attack_db * self.share(fast_rise - slow_rise)
                + self.sustain_db * self.share(slow_fall - fast_fall)
        }
    }

    /// Shapes only the low or high band: the rest passes untouched.
    fn render_band(&mut self, inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]) {
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let high = self.band != BAND_LOW;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let (low_left, low_right) =
                (self.splitters[0].low(*left), self.splitters[1].low(*right));
            let (band_left, band_right) = if high {
                (left - low_left, right - low_right)
            } else {
                (low_left, low_right)
            };
            let change = self.change_db(band_left.abs().max(band_right.abs()));
            let extra = db_to_lin(change) - 1.0;
            let output = self.output.peek(frame);
            out_left[frame] = self.drive(left + band_left * extra) * output;
            out_right[frame] = self.drive(right + band_right * extra) * output;
        }
        self.output.advance(in_left.len());
    }

    #[inline]
    fn drive(&self, sample: f32) -> f32 {
        saturate(sample, self.drive, self.drive_db / DRIVE_FADE_DB)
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
        for splitter in &mut self.splitters {
            splitter.stages.iter_mut().for_each(Biquad::reset);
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
            SPLIT => {
                self.split_hz = value.clamp(SPLIT_RANGE.0, SPLIT_RANGE.1);
                self.update_split();
            }
            BAND => self.band = value.round().clamp(0.0, BAND_HIGH as f64) as usize,
            DRIVE => {
                self.drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1) as f32;
                self.drive = db_to_lin(self.drive_db);
            }
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        if self.band != BAND_FULL {
            self.render_band(inputs, outputs);
            return;
        }
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let change_db = self.change_db(left.abs().max(right.abs()));
            let gain = db_to_lin(change_db) * self.output.peek(frame);
            out_left[frame] = self.drive(left * gain);
            out_right[frame] = self.drive(right * gain);
        }
        self.output.advance(in_left.len());
    }
}
