//! The Dust Deck processor.
//!
//! Per frame, the tape half: the input goes into a delay line and each
//! channel reads it back around a fixed base delay, swung by wow (sine plus
//! random drift) and flutter. Stereo wobble runs the right channel's LFOs
//! behind the left's. Then saturation, the head bump, hiss, and the high
//! roll-off of the tape speed. The vinyl half adds crackle, fine dust, pops
//! and rumble. Output gain and mix close the chain. The dry signal is read
//! from the same line at the base delay, so the two stay aligned and the
//! whole effect has the base delay as latency. Settings that the macro or
//! ramps move are recomputed once per control block.

use std::f64::consts::TAU;

use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, DcBlocker, DelayLine, Lfo, MS_PER_SECOND, SmoothedParam, control_block,
    db_to_lin, flush_denormal, ms_to_frames, one_pole_coef,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, hz_param,
    metered_effect_factory, percent_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of Dust Deck.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(DUSTDECK_ID, NAME, params, || {
        Box::new(EffectProcessor::new(DustDeck::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(DUSTDECK_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(DustDeck::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        percent_param(WEAR, WEAR_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        ParamDescriptor::choice(
            TAPE_SPEED,
            TAPE_SPEED_NAME,
            &TAPE_SPEED_LABELS,
            TAPE_SPEED_DEFAULT,
        ),
        percent_param(WOW, WOW_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(WOW_RATE, WOW_RATE_NAME, WOW_RATE_RANGE, WOW_RATE_DEFAULT),
        percent_param(FLUTTER, FLUTTER_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(
            FLUTTER_RATE,
            FLUTTER_RATE_NAME,
            FLUTTER_RATE_RANGE,
            FLUTTER_RATE_DEFAULT,
        ),
        percent_param(WOBBLE, WOBBLE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(SATURATION, SATURATION_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        db_param(
            HEAD_BUMP,
            HEAD_BUMP_NAME,
            HEAD_BUMP_RANGE,
            HEAD_BUMP_DEFAULT,
        ),
        percent_param(HISS, HISS_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(CRACKLE, CRACKLE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        hz_param(DENSITY, DENSITY_NAME, DENSITY_RANGE, DENSITY_DEFAULT),
        percent_param(DUST, DUST_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(POPS, POPS_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        percent_param(RUMBLE, RUMBLE_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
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

    /// Noise in 0..1.
    #[inline]
    fn unit(&mut self) -> f32 {
        (self.next() + 1.0) * 0.5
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

/// Delay swing in frames that bends pitch by `cents` at `hz`.
fn swing_frames(cents: f64, hz: f64, rate: f64) -> f64 {
    (2.0_f64.powf(cents / 1_200.0) - 1.0) * rate / (TAU * hz)
}

/// A random event: fires with `chance` a frame, sized from `floor` to 1
/// with a random sign. Draws two values whether it fires or not.
#[inline]
fn event(noise: &mut Noise, chance: f32, floor: f32) -> f32 {
    let spawn = noise.unit();
    let strike = noise.next();
    if spawn < chance {
        (floor + (1.0 - floor) * strike.abs()).copysign(strike)
    } else {
        0.0
    }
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
        // Draws every frame, so the noise stream never depends on timing.
        let draw = noise.next();
        if self.countdown == 0 {
            self.target = draw;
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
    /// LFO phase of the right channel behind the left, in cycles.
    wobble: f32,
    saturation: f32,
    drive: f32,
    drive_norm: f32,
    bump: bool,
    rolloff: bool,
    hiss: f32,
    crackle_chance: f32,
    crackle_level: f32,
    dust_chance: f32,
    dust_level: f32,
    pop_chance: f32,
    pop_level: f32,
    rumble: f32,
    gain: f32,
    mix: f32,
}

/// The state of one channel.
struct Channel {
    line: DelayLine,
    /// Where the wet signal is read now, in frames.
    delay: f32,
    dc: DcBlocker,
    bump: Biquad,
    rolloff: Biquad,
    hiss: f32,
    crackle: Biquad,
    dust: Biquad,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            line: DelayLine::default(),
            delay: 0.0,
            dc: DcBlocker::new(),
            bump: Biquad::new(),
            rolloff: Biquad::new(),
            hiss: 0.0,
            crackle: Biquad::new(),
            dust: Biquad::new(),
        }
    }
}

impl Channel {
    fn clear(&mut self, base: usize) {
        self.line.clear();
        self.delay = base as f32;
        self.dc.reset();
        self.bump.reset();
        self.rolloff.reset();
        self.hiss = 0.0;
        self.crackle.reset();
        self.dust.reset();
    }
}

pub(super) struct DustDeck {
    rate: f64,
    speed: usize,
    wow_rate: f64,
    flutter_rate: f64,
    density: f64,
    wear: SmoothedParam,
    wow: SmoothedParam,
    flutter: SmoothedParam,
    wobble: SmoothedParam,
    saturation: SmoothedParam,
    head_bump: SmoothedParam,
    hiss: SmoothedParam,
    crackle: SmoothedParam,
    dust: SmoothedParam,
    pops: SmoothedParam,
    rumble: SmoothedParam,
    output: SmoothedParam,
    mix: SmoothedParam,
    /// Settings changed since the last control block.
    dirty: bool,
    block: Block,
    /// Base delay in frames, also the latency.
    base: usize,
    wow_lfo: Lfo,
    flutter_lfo: Lfo,
    swell_lfo: Lfo,
    swell_increment: f32,
    drift: Drift,
    noise: Noise,
    hiss_coef: f32,
    /// Shared by both channels: pops and rumble are mono, like a warped
    /// record.
    pop: Biquad,
    rumble_filter: Biquad,
    channels: [Channel; CHANNELS],
}

impl DustDeck {
    pub(super) fn new() -> Self {
        let amount = AMOUNT_DEFAULT as f32;
        let mut deck = Self {
            rate: DEFAULT_SAMPLE_RATE,
            speed: TAPE_SPEED_DEFAULT,
            wow_rate: WOW_RATE_DEFAULT,
            flutter_rate: FLUTTER_RATE_DEFAULT,
            density: DENSITY_DEFAULT,
            wear: SmoothedParam::new(amount),
            wow: SmoothedParam::new(amount),
            flutter: SmoothedParam::new(amount),
            wobble: SmoothedParam::new(amount),
            saturation: SmoothedParam::new(amount),
            head_bump: SmoothedParam::new(HEAD_BUMP_DEFAULT as f32),
            hiss: SmoothedParam::new(amount),
            crackle: SmoothedParam::new(amount),
            dust: SmoothedParam::new(amount),
            pops: SmoothedParam::new(amount),
            rumble: SmoothedParam::new(amount),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            dirty: true,
            block: Block::default(),
            base: ms_to_frames(BASE_DELAY_MS, DEFAULT_SAMPLE_RATE),
            wow_lfo: Lfo::default(),
            flutter_lfo: Lfo::default(),
            swell_lfo: Lfo::default(),
            swell_increment: 0.0,
            drift: Drift::default(),
            noise: Noise(NOISE_SEED),
            hiss_coef: 0.0,
            pop: Biquad::new(),
            rumble_filter: Biquad::new(),
            channels: Default::default(),
        };
        deck.update();
        deck
    }

    fn smoothed(&mut self) -> [&mut SmoothedParam; 13] {
        [
            &mut self.wear,
            &mut self.wow,
            &mut self.flutter,
            &mut self.wobble,
            &mut self.saturation,
            &mut self.head_bump,
            &mut self.hiss,
            &mut self.crackle,
            &mut self.dust,
            &mut self.pops,
            &mut self.rumble,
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
        let wear = f64::from(self.wear.current());
        let worn = |value: f32, add: f64| (f64::from(value) + wear * add).min(AMOUNT_RANGE.1);
        let wow = worn(self.wow.current(), WEAR_WOW);
        let flutter = worn(self.flutter.current(), WEAR_FLUTTER);
        let saturation = worn(self.saturation.current(), WEAR_SATURATION);
        let hiss = worn(self.hiss.current(), WEAR_HISS);
        let crackle = worn(self.crackle.current(), WEAR_CRACKLE);
        let dust = worn(self.dust.current(), WEAR_DUST);
        let pops = worn(self.pops.current(), WEAR_POPS);
        let rumble = worn(self.rumble.current(), WEAR_RUMBLE);
        let bump_db =
            (f64::from(self.head_bump.current()) + wear * WEAR_HEAD_BUMP_DB).min(HEAD_BUMP_RANGE.1);

        // Wow and flutter, scaled down together if they would leave the line.
        let mut wow_swing = swing_frames(wow * WOW_MAX_CENTS, self.wow_rate, rate);
        let mut flutter_swing = swing_frames(flutter * FLUTTER_MAX_CENTS, self.flutter_rate, rate);
        let total = wow_swing * (1.0 + f64::from(DRIFT_SHARE)) + flutter_swing;
        let most = MAX_SWING_MS / MS_PER_SECOND * rate;
        if total > most {
            wow_swing *= most / total;
            flutter_swing *= most / total;
        }

        let corner = SPEED_CUTOFF_HZ[self.speed];
        let cutoff = corner * (WEAR_CUTOFF_HZ / corner).powf(wear);
        let rolloff = Coeffs::low_pass(cutoff.min(rate * 0.45), ROLLOFF_Q, rate);
        let bump = Coeffs::peaking(SPEED_BUMP_HZ[self.speed], HEAD_BUMP_Q, bump_db, rate);
        for channel in &mut self.channels {
            channel.rolloff.set(rolloff);
            channel.bump.set(bump);
        }

        let drive = 1.0 + saturation * SATURATION_DRIVE * SPEED_DRIVE[self.speed];
        self.block = Block {
            wow_swing: wow_swing as f32,
            flutter_swing: flutter_swing as f32,
            wow_increment: (self.wow_rate / rate) as f32,
            flutter_increment: (self.flutter_rate / rate) as f32,
            wobble: self.wobble.current() * WOBBLE_PHASE,
            saturation: saturation as f32,
            drive: drive as f32,
            drive_norm: (drive * drive.tanh()).sqrt() as f32,
            bump: bump_db > 0.0,
            rolloff: cutoff < ROLLOFF_OPEN,
            hiss: hiss as f32 * db_to_lin(HISS_MAX_DB),
            crackle_chance: (self.density / rate) as f32,
            crackle_level: crackle as f32 * CRACKLE_LEVEL,
            dust_chance: (dust * DUST_RATE / rate) as f32,
            dust_level: dust as f32 * DUST_LEVEL,
            pop_chance: (pops * POP_RATE / rate) as f32,
            pop_level: pops as f32 * POP_LEVEL,
            rumble: rumble as f32 * RUMBLE_LEVEL,
            gain: self.output.current(),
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
        let bias_offset = SATURATION_BIAS.tanh();
        let base = self.base as f32;
        for frame in start..end {
            let drift = self.drift.next(&mut self.noise);

            // The same draws every frame, whatever the settings, so a render
            // depends only on the seed and the input.
            let hiss_noise = [self.noise.next(), self.noise.next()];
            let crackle = event(&mut self.noise, block.crackle_chance, CRACKLE_FLOOR);
            let pan = self.noise.unit();
            let dust = event(&mut self.noise, block.dust_chance, 0.0);
            let dust_side = self.noise.unit() < 0.5;
            let pop = event(&mut self.noise, block.pop_chance, POP_FLOOR);
            let rumble_noise = self.noise.next();

            let swell = 1.0 + RUMBLE_SWELL * self.swell_lfo.sine(0.0);
            let rumble = self.rumble_filter.process(rumble_noise) * block.rumble * swell;
            let pop = self.pop.process(pop * block.pop_level);
            let clicks = [
                crackle * block.crackle_level * (1.0 - pan),
                crackle * block.crackle_level * pan,
            ];
            let ticks = [
                if dust_side { dust } else { 0.0 },
                if dust_side { 0.0 } else { dust },
            ];
            let noise_floor = pop + rumble;

            for (index, channel) in self.channels.iter_mut().enumerate() {
                let lag = if index == 0 { 0.0 } else { -block.wobble };
                let swing = block.wow_swing * (self.wow_lfo.sine(lag) + DRIFT_SHARE * drift)
                    + block.flutter_swing * self.flutter_lfo.sine(lag);
                let target = base + swing;
                channel.delay += (target - channel.delay).clamp(-DELAY_SLEW, DELAY_SLEW);

                let input = inputs[index][frame];
                let dry = channel.line.read(self.base);
                let mut wet = channel.line.read_frac(channel.delay);
                channel.line.push(input);

                let shaped =
                    ((block.drive * wet + SATURATION_BIAS).tanh() - bias_offset) / block.drive_norm;
                wet += block.saturation * channel.dc.process(shaped - wet);

                let bumped = channel.bump.process(wet);
                if block.bump {
                    wet = bumped;
                }

                channel.hiss = flush_denormal(
                    hiss_noise[index] + (channel.hiss - hiss_noise[index]) * self.hiss_coef,
                );
                wet += block.hiss * channel.hiss;

                let rolled = channel.rolloff.process(wet);
                if block.rolloff {
                    wet = rolled;
                }

                wet += channel.crackle.process(clicks[index])
                    + channel.dust.process(ticks[index] * block.dust_level)
                    + noise_floor;

                outputs[index][frame] =
                    flush_denormal(dry * (1.0 - block.mix) + wet * block.gain * block.mix);
            }
            self.wow_lfo.advance(block.wow_increment);
            self.flutter_lfo.advance(block.flutter_increment);
            self.swell_lfo.advance(self.swell_increment);
        }
    }
}

impl DustDeck {
    /// Zeroes filter state that has decayed to nearly nothing.
    fn flush(&mut self) {
        self.pop.flush(DENORMAL_FLOOR);
        self.rumble_filter.flush(DENORMAL_FLOOR);
        for channel in &mut self.channels {
            for filter in [
                &mut channel.bump,
                &mut channel.rolloff,
                &mut channel.crackle,
                &mut channel.dust,
            ] {
                filter.flush(DENORMAL_FLOOR);
            }
        }
    }
}

impl Effect for DustDeck {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for param in self.smoothed() {
            param.set_rate(sample_rate);
            param.snap();
        }
        self.wear.set_ramp(sample_rate, WEAR_GLIDE_SECONDS);
        self.rate = sample_rate;
        self.base = ms_to_frames(BASE_DELAY_MS, sample_rate);
        let longest = ms_to_frames(BASE_DELAY_MS + MAX_SWING_MS, sample_rate) + 4;
        let crackle = Coeffs::band_pass(CRACKLE_HZ, CRACKLE_Q, sample_rate);
        let dust = Coeffs::band_pass(DUST_HZ.min(sample_rate * 0.45), DUST_Q, sample_rate);
        for channel in &mut self.channels {
            channel.line.allocate(longest);
            channel.crackle.set(crackle);
            channel.dust.set(dust);
            channel.dc.set_rate(sample_rate);
        }
        self.pop.set(Coeffs::band_pass(POP_HZ, POP_Q, sample_rate));
        self.rumble_filter
            .set(Coeffs::low_pass(RUMBLE_HZ, RUMBLE_Q, sample_rate));
        self.swell_increment = (RUMBLE_SWELL_HZ / sample_rate) as f32;
        self.hiss_coef = one_pole_coef(HISS_TONE_HZ, sample_rate);
        self.drift.coef = one_pole_coef(DRIFT_GLIDE_HZ, sample_rate);
        self.drift.hold = (DRIFT_HOLD_SECONDS * sample_rate).max(1.0) as usize;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.wow_lfo.reset();
        self.flutter_lfo.reset();
        self.swell_lfo.reset();
        self.drift.reset();
        self.noise = Noise(NOISE_SEED);
        self.pop.reset();
        self.rumble_filter.reset();
        let base = self.base;
        self.channels
            .iter_mut()
            .for_each(|channel| channel.clear(base));
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let amount = |value: f64| limit(value, AMOUNT_RANGE, AMOUNT_DEFAULT) as f32;
        match id {
            WEAR => self.wear.set(amount(value)),
            TAPE_SPEED => {
                let last = (TAPE_SPEED_LABELS.len() - 1) as f64;
                let fallback = TAPE_SPEED_DEFAULT as f64;
                self.speed = limit(value.round(), (0.0, last), fallback) as usize;
            }
            WOW => self.wow.set(amount(value)),
            WOW_RATE => self.wow_rate = limit(value, WOW_RATE_RANGE, WOW_RATE_DEFAULT),
            FLUTTER => self.flutter.set(amount(value)),
            FLUTTER_RATE => {
                self.flutter_rate = limit(value, FLUTTER_RATE_RANGE, FLUTTER_RATE_DEFAULT);
            }
            WOBBLE => self.wobble.set(amount(value)),
            SATURATION => self.saturation.set(amount(value)),
            HEAD_BUMP => self
                .head_bump
                .set(limit(value, HEAD_BUMP_RANGE, HEAD_BUMP_DEFAULT) as f32),
            HISS => self.hiss.set(amount(value)),
            CRACKLE => self.crackle.set(amount(value)),
            DENSITY => self.density = limit(value, DENSITY_RANGE, DENSITY_DEFAULT),
            DUST => self.dust.set(amount(value)),
            POPS => self.pops.set(amount(value)),
            RUMBLE => self.rumble.set(amount(value)),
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
            self.flush();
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
