//! The Undertow processor.
//!
//! Per frame: the input goes into a delay line and is read back around a
//! fixed base delay, swung by wow (sine plus random drift) and flutter.
//! Then saturation, head bump, bit and rate crush, hiss and crackle, the
//! tone low-pass (24 dB a octave), the smear all-passes, output gain and
//! mix. The dry signal is read from the same line at the base delay, so the
//! two stay aligned and the whole effect has the base delay as latency.
//! Settings that macros or ramps move are recomputed once per control block.

use std::f64::consts::TAU;

use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, DcBlocker, DelayLine, Lfo, MS_PER_SECOND, SmoothedParam, control_block,
    db_to_lin, ms_to_frames, one_pole_coef,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, metered_effect_factory,
    number_param, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::builtin::instrument::{Filter, FilterState};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(UNDERTOW_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Undertow::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        percent_param(AGE, AGE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(SUBMERGE, SUBMERGE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(WOW, WOW_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(WOW_RATE, WOW_RATE_NAME, WOW_RATE_RANGE, WOW_RATE_DEFAULT),
        percent_param(FLUTTER, FLUTTER_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(
            FLUTTER_RATE,
            FLUTTER_RATE_NAME,
            FLUTTER_RATE_RANGE,
            FLUTTER_RATE_DEFAULT,
        ),
        percent_param(SATURATION, SATURATION_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        db_param(
            HEAD_BUMP,
            HEAD_BUMP_NAME,
            HEAD_BUMP_RANGE,
            HEAD_BUMP_DEFAULT,
        ),
        percent_param(HISS, HISS_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(CRACKLE, CRACKLE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(TONE, TONE_NAME, TONE_RANGE, TONE_DEFAULT),
        number_param(BITS, BITS_NAME, BITS_RANGE, BITS_DEFAULT),
        hz_param(RATE, RATE_NAME, RATE_RANGE, RATE_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// Deterministic white noise in -1..1.
struct Noise(u32);

impl Noise {
    #[inline]
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// `value` inside `range`, or `fallback` for NaN.
fn limit(value: f64, range: (f64, f64), fallback: f64) -> f64 {
    if value.is_nan() {
        fallback
    } else {
        value.clamp(range.0, range.1)
    }
}

/// A frequency `share` of the way from open down to `end`, on a log scale.
pub(super) fn sweep_down(end: f64, share: f64) -> f64 {
    OPEN_HZ * (end / OPEN_HZ).powf(share)
}

/// Delay swing in frames that bends pitch by `cents` at `hz`.
fn swing_frames(cents: f64, hz: f64, rate: f64) -> f64 {
    (2.0_f64.powf(cents / 1_200.0) - 1.0) * rate / (TAU * hz)
}

/// Slow random movement of the tape speed, in -1..1.
#[derive(Default)]
struct Drift {
    value: f32,
    target: f32,
    coef: f32,
    hold: usize,
    countdown: usize,
}

impl Drift {
    fn reset(&mut self) {
        self.value = 0.0;
        self.target = 0.0;
        self.countdown = 0;
    }

    #[inline]
    fn next(&mut self, noise: &mut Noise) -> f32 {
        if self.countdown == 0 {
            self.target = noise.next();
            self.countdown = self.hold;
        }
        self.countdown -= 1;
        self.value = self.target + (self.value - self.target) * self.coef;
        self.value
    }
}

/// Settings of one control block, worked out from the parameters.
#[derive(Default)]
struct Block {
    wow_swing: f32,
    flutter_swing: f32,
    wow_increment: f32,
    flutter_increment: f32,
    saturation: f32,
    drive: f32,
    drive_norm: f32,
    bump: bool,
    /// Quantization steps per unit, or 0 when quantizing is off.
    levels: f32,
    /// Crush clock step in held samples per frame, and whether it holds.
    crush_step: f64,
    crush_hold: bool,
    hiss: f32,
    crackle_chance: f32,
    crackle_level: f32,
    low_pass: bool,
    smear: f32,
    gain: f32,
    mix: f32,
}

/// The state of one channel.
struct Channel {
    line: DelayLine,
    dc: DcBlocker,
    bump: Biquad,
    low: [FilterState; 2],
    hiss: f32,
    crackle: Biquad,
    held: f32,
    smear: [DelayLine; SMEAR_MS.len()],
    smear_len: [usize; SMEAR_MS.len()],
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            line: DelayLine::default(),
            dc: DcBlocker::new(),
            bump: Biquad::new(),
            low: [FilterState::default(); 2],
            hiss: 0.0,
            crackle: Biquad::new(),
            held: 0.0,
            smear: Default::default(),
            smear_len: [1; SMEAR_MS.len()],
        }
    }
}

impl Channel {
    fn clear(&mut self) {
        self.line.clear();
        self.dc.reset();
        self.bump.reset();
        self.low = [FilterState::default(); 2];
        self.hiss = 0.0;
        self.crackle.reset();
        self.held = 0.0;
        self.smear.iter_mut().for_each(DelayLine::clear);
    }

    /// The all-pass chain, flat in magnitude.
    #[inline]
    fn smear(&mut self, input: f32) -> f32 {
        let mut signal = input;
        for (line, length) in self.smear.iter_mut().zip(self.smear_len) {
            let delayed = line.read(length);
            let stored = signal + delayed * SMEAR_GAIN;
            line.push(stored);
            signal = delayed - stored * SMEAR_GAIN;
        }
        signal
    }
}

pub(super) struct Undertow {
    rate: f64,
    wow_rate: f64,
    flutter_rate: f64,
    tone: f64,
    bits: f64,
    crush_rate: f64,
    age: SmoothedParam,
    submerge: SmoothedParam,
    wow: SmoothedParam,
    flutter: SmoothedParam,
    saturation: SmoothedParam,
    head_bump: SmoothedParam,
    hiss: SmoothedParam,
    crackle: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    /// Settings changed since the last control block.
    dirty: bool,
    block: Block,
    /// Base delay in frames, also the latency.
    base: usize,
    /// Where the wet signal is read now, in frames.
    delay: f32,
    wow_lfo: Lfo,
    flutter_lfo: Lfo,
    drift: Drift,
    noise: Noise,
    hiss_coef: f32,
    /// The tone low-pass, two of these in series.
    low: Filter,
    crush_phase: f64,
    channels: [Channel; CHANNELS],
}

impl Undertow {
    pub(super) fn new() -> Self {
        let amount = AMOUNT_DEFAULT as f32;
        let mut undertow = Self {
            rate: DEFAULT_SAMPLE_RATE,
            wow_rate: WOW_RATE_DEFAULT,
            flutter_rate: FLUTTER_RATE_DEFAULT,
            tone: TONE_DEFAULT,
            bits: BITS_DEFAULT,
            crush_rate: RATE_DEFAULT,
            age: SmoothedParam::new(amount),
            submerge: SmoothedParam::new(amount),
            wow: SmoothedParam::new(amount),
            flutter: SmoothedParam::new(amount),
            saturation: SmoothedParam::new(amount),
            head_bump: SmoothedParam::new(HEAD_BUMP_DEFAULT as f32),
            hiss: SmoothedParam::new(amount),
            crackle: SmoothedParam::new(amount),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            dirty: true,
            block: Block::default(),
            base: ms_to_frames(BASE_DELAY_MS, DEFAULT_SAMPLE_RATE),
            delay: 0.0,
            wow_lfo: Lfo::default(),
            flutter_lfo: Lfo::default(),
            drift: Drift::default(),
            noise: Noise(NOISE_SEED),
            hiss_coef: 0.0,
            low: Filter::new(OPEN_HZ, 1.0 / LOW_PASS_Q, DEFAULT_SAMPLE_RATE),
            crush_phase: 1.0,
            channels: Default::default(),
        };
        undertow.update();
        undertow
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 10] {
        [
            &mut self.age,
            &mut self.submerge,
            &mut self.wow,
            &mut self.flutter,
            &mut self.saturation,
            &mut self.head_bump,
            &mut self.hiss,
            &mut self.crackle,
            &mut self.output,
            &mut self.mix,
        ]
    }

    fn ramping(&mut self) -> bool {
        self.smoothed().iter().any(|param| param.is_ramping())
    }

    /// Works out the block settings from the current parameter values.
    fn update(&mut self) {
        let rate = self.rate;
        let age = f64::from(self.age.current());
        let submerge = f64::from(self.submerge.current());
        let aged = |value: f32, add: f64| (f64::from(value) + age * add).min(AMOUNT_RANGE.1);
        let wow = aged(self.wow.current(), AGE_WOW);
        let flutter = aged(self.flutter.current(), AGE_FLUTTER);
        let saturation = aged(self.saturation.current(), AGE_SATURATION);
        let hiss = aged(self.hiss.current(), AGE_HISS);
        let crackle = aged(self.crackle.current(), AGE_CRACKLE);
        let bump_db =
            (f64::from(self.head_bump.current()) + age * AGE_HEAD_BUMP_DB).min(HEAD_BUMP_RANGE.1);

        // Wow and flutter, scaled down together if they would leave the line.
        let wow_cents = wow * WOW_MAX_CENTS + submerge * SUBMERGE_CENTS;
        let mut wow_swing = swing_frames(wow_cents, self.wow_rate, rate);
        let mut flutter_swing = swing_frames(flutter * FLUTTER_MAX_CENTS, self.flutter_rate, rate);
        let total = wow_swing * (1.0 + f64::from(DRIFT_SHARE)) + flutter_swing;
        let most = MAX_SWING_MS / MS_PER_SECOND * rate;
        if total > most {
            wow_swing *= most / total;
            flutter_swing *= most / total;
        }

        let drive = 1.0 + saturation * SATURATION_DRIVE;
        let cutoff = self
            .tone
            .min(sweep_down(AGE_CUTOFF_HZ, age))
            .min(sweep_down(SUBMERGE_CUTOFF_HZ, submerge));
        let low_pass = cutoff < LOW_PASS_OPEN;
        self.low = Filter::new(cutoff, 1.0 / (LOW_PASS_Q + submerge * SUBMERGE_Q), rate);
        let bump = Coeffs::peaking(HEAD_BUMP_HZ, HEAD_BUMP_Q, bump_db, rate);
        for channel in &mut self.channels {
            channel.bump.set(bump);
        }

        let quantize = self.bits < BITS_OFF;
        self.block = Block {
            wow_swing: wow_swing as f32,
            flutter_swing: flutter_swing as f32,
            wow_increment: (self.wow_rate / rate) as f32,
            flutter_increment: (self.flutter_rate / rate) as f32,
            saturation: saturation as f32,
            drive: drive as f32,
            drive_norm: (drive * drive.tanh()).sqrt() as f32,
            bump: bump_db > 0.0,
            // Half the levels per side: 1 bit is just the sign.
            levels: if quantize {
                2.0_f64.powf(self.bits - 1.0) as f32
            } else {
                0.0
            },
            crush_step: self.crush_rate / rate,
            crush_hold: self.crush_rate < rate,
            hiss: hiss as f32 * db_to_lin(HISS_MAX_DB),
            crackle_chance: (crackle * CRACKLE_MAX_RATE / rate) as f32,
            crackle_level: crackle as f32 * CRACKLE_LEVEL,
            low_pass,
            smear: submerge as f32 * SUBMERGE_SMEAR,
            gain: self.output.current() * db_to_lin(submerge as f32 * SUBMERGE_GAIN_DB),
            mix: self.mix.current(),
        };
        self.dirty = false;
    }

    /// Renders `start..end` with the current block settings.
    fn render_span(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: &mut [&mut [f32]; CHANNELS],
        start: usize,
        end: usize,
    ) {
        let block = &self.block;
        let low_filter = self.low;
        let bias_offset = SATURATION_BIAS.tanh();
        for frame in start..end {
            let drift = self.drift.next(&mut self.noise);
            let swing = block.wow_swing * (self.wow_lfo.sine(0.0) + DRIFT_SHARE * drift)
                + block.flutter_swing * self.flutter_lfo.sine(0.0);
            let target = self.base as f32 + swing;
            self.delay += (target - self.delay).clamp(-DELAY_SLEW, DELAY_SLEW);
            let delay = self.delay;
            self.wow_lfo.advance(block.wow_increment);
            self.flutter_lfo.advance(block.flutter_increment);

            // The same draws every frame, whatever the settings, so a render
            // depends only on the seed and the input.
            let hiss_noise = [self.noise.next(), self.noise.next()];
            let spawn = (self.noise.next() + 1.0) * 0.5;
            let strike = self.noise.next();
            let click = if spawn < block.crackle_chance {
                let size = CRACKLE_FLOOR + (1.0 - CRACKLE_FLOOR) * strike.abs();
                size.copysign(strike) * block.crackle_level
            } else {
                0.0
            };

            self.crush_phase += block.crush_step;
            let take = self.crush_phase >= 1.0;
            if take {
                self.crush_phase -= 1.0;
            }

            for (index, channel) in self.channels.iter_mut().enumerate() {
                let input = inputs[index][frame];
                let dry = channel.line.read(self.base);
                let mut wet = channel.line.read_frac(delay);
                channel.line.push(input);

                let shaped =
                    ((block.drive * wet + SATURATION_BIAS).tanh() - bias_offset) / block.drive_norm;
                wet += block.saturation * channel.dc.process(shaped - wet);

                let bumped = channel.bump.process(wet);
                if block.bump {
                    wet = bumped;
                }

                if block.levels > 0.0 {
                    if !block.crush_hold || take {
                        channel.held = (wet * block.levels).round() / block.levels;
                    }
                    wet = channel.held;
                } else if block.crush_hold {
                    if take {
                        channel.held = wet;
                    }
                    wet = channel.held;
                }

                channel.hiss =
                    hiss_noise[index] + (channel.hiss - hiss_noise[index]) * self.hiss_coef;
                wet += block.hiss * channel.hiss + channel.crackle.process(click);

                let first = channel.low[0].next(f64::from(wet), low_filter, LOW_PASS_MODE);
                let low = channel.low[1].next(first, low_filter, LOW_PASS_MODE) as f32;
                channel
                    .low
                    .iter_mut()
                    .for_each(|stage| stage.flush(DENORMAL_FLOOR));
                if block.low_pass {
                    wet = low;
                }

                wet += block.smear * (channel.smear(wet) - wet);
                outputs[index][frame] = dry * (1.0 - block.mix) + wet * block.gain * block.mix;
            }
        }
    }
}

impl Effect for Undertow {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        for param in [&mut self.age, &mut self.submerge] {
            param.set_ramp(sample_rate, MACRO_GLIDE_SECONDS);
        }
        self.rate = sample_rate;
        self.base = ms_to_frames(BASE_DELAY_MS, sample_rate);
        let longest = ms_to_frames(BASE_DELAY_MS + MAX_SWING_MS, sample_rate) + 4;
        let crackle = Coeffs::band_pass(CRACKLE_HZ, CRACKLE_Q, sample_rate);
        for (index, channel) in self.channels.iter_mut().enumerate() {
            channel.line.allocate(longest);
            channel.crackle.set(crackle);
            channel.dc.set_rate(sample_rate);
            let stretch = if index == 0 { 1.0 } else { SMEAR_STEREO };
            for (slot, ms) in SMEAR_MS.iter().enumerate() {
                let length = ms_to_frames(ms * stretch, sample_rate).max(1);
                channel.smear_len[slot] = length;
                channel.smear[slot].allocate(length + 1);
            }
        }
        self.hiss_coef = one_pole_coef(HISS_TONE_HZ, sample_rate);
        self.drift.coef = one_pole_coef(DRIFT_GLIDE_HZ, sample_rate);
        self.drift.hold = (DRIFT_HOLD_SECONDS * sample_rate).max(1.0) as usize;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.wow_lfo.reset();
        self.flutter_lfo.reset();
        self.drift.reset();
        self.noise = Noise(NOISE_SEED);
        self.crush_phase = 1.0;
        self.delay = self.base as f32;
        self.channels.iter_mut().for_each(Channel::clear);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let amount = |value: f64| limit(value, AMOUNT_RANGE, AMOUNT_DEFAULT) as f32;
        match id {
            AGE => self.age.set(amount(value)),
            SUBMERGE => self.submerge.set(amount(value)),
            WOW => self.wow.set(amount(value)),
            WOW_RATE => self.wow_rate = limit(value, WOW_RATE_RANGE, WOW_RATE_DEFAULT),
            FLUTTER => self.flutter.set(amount(value)),
            FLUTTER_RATE => {
                self.flutter_rate = limit(value, FLUTTER_RATE_RANGE, FLUTTER_RATE_DEFAULT);
            }
            SATURATION => self.saturation.set(amount(value)),
            HEAD_BUMP => self
                .head_bump
                .set(limit(value, HEAD_BUMP_RANGE, HEAD_BUMP_DEFAULT) as f32),
            HISS => self.hiss.set(amount(value)),
            CRACKLE => self.crackle.set(amount(value)),
            TONE => self.tone = limit(value, TONE_RANGE, TONE_DEFAULT),
            BITS => self.bits = limit(value, BITS_RANGE, BITS_DEFAULT),
            RATE => self.crush_rate = limit(value, RATE_RANGE, RATE_DEFAULT),
            OUTPUT => self
                .output
                .set(db_to_lin(limit(value, OUTPUT_RANGE, OUTPUT_DEFAULT) as f32)),
            MIX => self.mix.set(limit(value, MIX_RANGE, MIX_DEFAULT) as f32),
            _ => return,
        }
        self.dirty = true;
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let mut outputs = outputs;
        let frames = inputs[0].len();
        let mut start = 0;
        while start < frames {
            let ramping = self.ramping();
            let length = control_block(frames - start, ramping);
            if ramping || self.dirty {
                self.update();
            }
            self.render_span(inputs, &mut outputs, start, start + length);
            for param in self.smoothed() {
                param.advance(length);
            }
            start += length;
        }
    }

    fn latency(&self) -> u32 {
        self.base as u32
    }
}
