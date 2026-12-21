//! The Floorline processor.
//!
//! A 4th-order Linkwitz-Riley split at `Split`. The sub band stays clean,
//! optionally summed to mono, and is delayed to line up with the upper band.
//! The upper band runs through a biased shaper at 2x or 4x the rate, a DC
//! blocker and a tone low-pass, is blended with its clean self by `Mix`, then
//! widened or narrowed in mid/side. The bands sum back to an allpass of the
//! input, so with no drive the output keeps every frequency at its level.

use std::f32::consts::FRAC_PI_2;

use super::config::*;
use crate::builtin::dsp::{Biquad, Coeffs, DcBlocker, SmoothedParam, db_to_lin, flush_denormal};
use crate::builtin::dynamics_kit::{BandSplitter, Factor, MAX_BANDS, MAX_CROSSOVERS, Oversampler};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, hz_param, is_on,
    metered_effect_factory, number_param, percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(FLOORLINE_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Floorline::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        hz_param(SPLIT, SPLIT_NAME, SPLIT_RANGE, SPLIT_DEFAULT),
        toggle_param(MONO_SUB, MONO_SUB_NAME, true),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        ParamDescriptor::choice(SHAPE, SHAPE_NAME, &SHAPE_LABELS, SHAPE_DEFAULT),
        number_param(BIAS, BIAS_NAME, BIAS_RANGE, BIAS_DEFAULT),
        hz_param(TONE, TONE_NAME, TONE_RANGE, TONE_DEFAULT),
        percent_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        ParamDescriptor::choice(
            OVERSAMPLING,
            OVERSAMPLING_NAME,
            &OVERSAMPLING_LABELS,
            OVERSAMPLING_DEFAULT,
        ),
        db_param(SUB_LEVEL, SUB_LEVEL_NAME, LEVEL_RANGE, LEVEL_DEFAULT),
        db_param(HIGH_LEVEL, HIGH_LEVEL_NAME, LEVEL_RANGE, LEVEL_DEFAULT),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// The bare curve of each shape. Every one is bounded and passes zero.
#[inline]
fn curve(kind: u32, x: f32) -> f32 {
    match kind {
        HARD => x.clamp(-1.0, 1.0),
        // A sine fold: past full scale the wave turns back on itself.
        FOLD => (x * FRAC_PI_2).sin(),
        ASYM if x >= 0.0 => x.tanh(),
        ASYM => ASYM_NEGATIVE_CEILING * (x / ASYM_NEGATIVE_CEILING).tanh(),
        TUBE if x >= 0.0 => x.tanh(),
        TUBE => x / (TUBE_NEGATIVE_KNEE + x.abs()),
        BITTY => (x.tanh() * BITTY_LEVELS).round() / BITTY_LEVELS,
        _ => x.tanh(),
    }
}

/// `curve(gain * x + bias) - curve(bias)`: silence stays silent at any bias.
#[derive(Clone, Copy)]
pub(super) struct Shaper {
    kind: u32,
    gain: f32,
    bias: f32,
    offset: f32,
}

impl Shaper {
    pub(super) fn new(kind: u32, gain: f32, bias: f32) -> Self {
        Self {
            kind,
            gain,
            bias,
            offset: curve(kind, bias),
        }
    }

    #[inline]
    pub(super) fn apply(&self, x: f32) -> f32 {
        curve(self.kind, x * self.gain + self.bias) - self.offset
    }
}

/// A fixed delay of up to `DELAY_FRAMES - 1` frames. Allocation free.
#[derive(Clone, Copy)]
struct Delay {
    buffer: [f32; DELAY_FRAMES],
    write: usize,
}

impl Delay {
    const fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_FRAMES],
            write: 0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    #[inline]
    fn process(&mut self, input: f32, frames: usize) -> f32 {
        self.buffer[self.write] = input;
        let output = self.buffer[(self.write + DELAY_FRAMES - frames) % DELAY_FRAMES];
        self.write = (self.write + 1) % DELAY_FRAMES;
        output
    }
}

#[derive(Clone, Copy)]
struct Channel {
    oversampler: Oversampler,
    sub_delay: Delay,
    clean_delay: Delay,
    dc: DcBlocker,
    tone: Biquad,
}

impl Channel {
    fn new() -> Self {
        Self {
            oversampler: Oversampler::new(),
            sub_delay: Delay::new(),
            clean_delay: Delay::new(),
            dc: DcBlocker::new(),
            tone: Biquad::new(),
        }
    }

    fn reset(&mut self) {
        self.oversampler.reset();
        self.sub_delay.reset();
        self.clean_delay.reset();
        self.dc.reset();
        self.tone.reset();
    }
}

fn factor_of(choice: usize) -> Factor {
    match choice {
        0 => Factor::One,
        1 => Factor::Two,
        _ => Factor::Four,
    }
}

pub(super) struct Floorline {
    rate: f64,
    split: f64,
    mono_sub: bool,
    drive_db: f64,
    kind: u32,
    bias: f32,
    shaper: Shaper,
    tone: f64,
    width: f32,
    factor: Factor,
    sub_level: f32,
    high_level: f32,
    output: SmoothedParam,
    mix: SmoothedParam,
    splitter: BandSplitter,
    channels: [Channel; CHANNELS],
}

impl Floorline {
    pub(super) fn new() -> Self {
        let mut floorline = Self {
            rate: DEFAULT_SAMPLE_RATE,
            split: SPLIT_DEFAULT,
            mono_sub: true,
            drive_db: DRIVE_DEFAULT,
            kind: SOFT,
            bias: BIAS_DEFAULT as f32,
            shaper: Shaper::new(SOFT, db_to_lin(DRIVE_DEFAULT as f32), 0.0),
            tone: TONE_DEFAULT,
            width: WIDTH_DEFAULT as f32,
            factor: factor_of(OVERSAMPLING_DEFAULT),
            sub_level: db_to_lin(LEVEL_DEFAULT as f32),
            high_level: db_to_lin(LEVEL_DEFAULT as f32),
            output: SmoothedParam::new(db_to_lin(OUTPUT_DEFAULT as f32)),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            splitter: BandSplitter::new(),
            channels: [Channel::new(); CHANNELS],
        };
        floorline.update_filters();
        floorline
    }

    fn update_filters(&mut self) {
        let mut splits = [0.0; MAX_CROSSOVERS];
        splits[0] = self.split;
        self.splitter.configure(2, &splits, self.rate);
        let tone = Coeffs::low_pass(self.tone, TONE_Q, self.rate);
        for channel in &mut self.channels {
            channel.tone.set(tone);
            channel.dc.set_rate(self.rate);
        }
    }

    fn update_shaper(&mut self) {
        self.shaper = Shaper::new(self.kind, db_to_lin(self.drive_db as f32), self.bias);
    }
}

impl Effect for Floorline {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        for smoothed in [&mut self.output, &mut self.mix] {
            smoothed.set_rate(sample_rate);
            smoothed.snap();
        }
        self.rate = sample_rate;
        self.update_filters();
        self.reset();
    }

    fn reset(&mut self) {
        self.splitter.reset();
        self.channels.iter_mut().for_each(Channel::reset);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if value.is_nan() {
            return;
        }
        match id {
            SPLIT => {
                self.split = value.clamp(SPLIT_RANGE.0, SPLIT_RANGE.1);
                self.update_filters();
            }
            MONO_SUB => self.mono_sub = is_on(value),
            DRIVE => {
                self.drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1);
                self.update_shaper();
            }
            SHAPE => {
                let last = (SHAPE_LABELS.len() - 1) as f64;
                self.kind = value.round().clamp(0.0, last) as u32;
                self.update_shaper();
            }
            BIAS => {
                self.bias = value.clamp(BIAS_RANGE.0, BIAS_RANGE.1) as f32;
                self.update_shaper();
            }
            TONE => {
                self.tone = value.clamp(TONE_RANGE.0, TONE_RANGE.1);
                self.update_filters();
            }
            WIDTH => self.width = value.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1) as f32,
            OVERSAMPLING => {
                let last = (OVERSAMPLING_LABELS.len() - 1) as f64;
                let factor = factor_of(value.round().clamp(0.0, last) as usize);
                if factor != self.factor {
                    self.factor = factor;
                    self.reset();
                }
            }
            SUB_LEVEL => {
                self.sub_level = db_to_lin(value.clamp(LEVEL_RANGE.0, LEVEL_RANGE.1) as f32);
            }
            HIGH_LEVEL => {
                self.high_level = db_to_lin(value.clamp(LEVEL_RANGE.0, LEVEL_RANGE.1) as f32);
            }
            OUTPUT => self
                .output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32)),
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
            _ => {}
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let [left_in, right_in] = inputs;
        let [left_out, right_out] = outputs;
        let frames = left_in.len();
        let latency = self.factor.latency();
        let factor = self.factor;
        let shaper = self.shaper;
        let open_tone = self.tone >= TONE_OPEN;
        let mut bands = [0.0_f32; MAX_BANDS];
        for frame in 0..frames {
            let mix = self.mix.peek(frame);
            let output = self.output.peek(frame);
            let input = [left_in[frame], right_in[frame]];
            let mut sub = [0.0_f32; CHANNELS];
            let mut high = [0.0_f32; CHANNELS];
            for (channel, state) in self.channels.iter_mut().enumerate() {
                self.splitter.split(channel, input[channel], &mut bands);
                let clean = state.clean_delay.process(bands[1], latency);
                let mut shaped = state
                    .oversampler
                    .process(factor, bands[1], |x| shaper.apply(x));
                shaped = state.dc.process(shaped);
                if !open_tone {
                    shaped = state.tone.process(shaped);
                }
                sub[channel] = state.sub_delay.process(bands[0], latency);
                high[channel] = clean + (shaped - clean) * mix;
            }
            if self.mono_sub {
                let mid = (sub[0] + sub[1]) * 0.5;
                sub = [mid; CHANNELS];
            }
            let mid = (high[0] + high[1]) * 0.5;
            let side = (high[0] - high[1]) * 0.5 * self.width;
            high = [mid + side, mid - side];
            let gain = output * self.high_level;
            let sub_gain = output * self.sub_level;
            left_out[frame] = flush_denormal(sub[0] * sub_gain + high[0] * gain);
            right_out[frame] = flush_denormal(sub[1] * sub_gain + high[1] * gain);
        }
        self.output.advance(frames);
        self.mix.advance(frames);
    }

    fn latency(&self) -> u32 {
        self.factor.latency() as u32
    }
}
