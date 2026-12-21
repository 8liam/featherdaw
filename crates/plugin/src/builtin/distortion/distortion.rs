//! The distortion processor.
//!
//! Signal path per channel: drive, shaper (optionally at twice the sample
//! rate), bit crush, sample-rate reduction, tone filter, output gain, mix.
//! The Thicken shape soft clips at full-scale-normalised gain, then runs a
//! feedback glue compressor whose ratio follows Drive, with makeup gain
//! capped at `THICKEN_MAX_MAKEUP_DB` and a soft ceiling after it.

use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, DcBlocker, Follower, SmoothedParam, db_to_lin, flush_denormal, lin_to_db,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, effect_factory, hz_param, is_on,
    metered_effect_factory, percent_param, stepped_param, toggle_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the distortion.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(DISTORTION_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Distortion::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(DISTORTION_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Distortion::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ParamDescriptor::choice(SHAPE, SHAPE_NAME, &SHAPE_LABELS, SHAPE_DEFAULT),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        hz_param(TONE, TONE_NAME, TONE_RANGE, TONE_DEFAULT),
        stepped_param(BITS, BITS_NAME, BITS_RANGE, BITS_DEFAULT),
        stepped_param(
            DOWNSAMPLE,
            DOWNSAMPLE_NAME,
            DOWNSAMPLE_RANGE,
            DOWNSAMPLE_DEFAULT,
        ),
        toggle_param(OVERSAMPLE, OVERSAMPLE_NAME, true),
        db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, OUTPUT_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

pub(super) fn shape(kind: u32, x: f32) -> f32 {
    match kind {
        SOFT | THICKEN => x.tanh(),
        HARD => x.clamp(-1.0, 1.0),
        // Different curves for the two halves add even harmonics.
        TUBE if x >= 0.0 => x.tanh(),
        TUBE => x / (TUBE_NEGATIVE_KNEE + x.abs()),
        _ => x,
    }
}

/// Two sections of a 4th-order low-pass.
#[derive(Clone, Copy)]
struct Anti {
    sections: [Biquad; 2],
}

impl Anti {
    const fn new() -> Self {
        Self {
            sections: [Biquad::new(); 2],
        }
    }

    fn set(&mut self, rate: f64) {
        for (section, q) in self.sections.iter_mut().zip(OVERSAMPLE_Q) {
            section.set(Coeffs::low_pass(
                rate * OVERSAMPLE_CUTOFF_RATIO / 2.0,
                q,
                rate,
            ));
        }
    }

    fn reset(&mut self) {
        self.sections.iter_mut().for_each(Biquad::reset);
    }

    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        self.sections
            .iter_mut()
            .fold(sample, |sample, section| section.process(sample))
    }
}

#[derive(Clone, Copy)]
struct Channel {
    up: Anti,
    down: Anti,
    tone: Biquad,
    dc: DcBlocker,
    held: f32,
    counter: u32,
    /// Thicken's compressor: level of its last output, and that output.
    glue: Follower,
    last: f32,
}

impl Channel {
    fn new() -> Self {
        Self {
            up: Anti::new(),
            down: Anti::new(),
            tone: Biquad::new(),
            dc: DcBlocker::new(),
            held: 0.0,
            counter: 0,
            glue: Follower::default(),
            last: 0.0,
        }
    }

    /// Thicken's glue stage on one base-rate sample.
    #[inline]
    fn glue(&mut self, sample: f32, thicken: &Thicken) -> f32 {
        let level = self.glue.follow(self.last.abs());
        let over = lin_to_db(level) - THICKEN_THRESHOLD_DB;
        let reduction = if over > 0.0 {
            over * (1.0 - 1.0 / thicken.ratio)
        } else {
            0.0
        };
        self.last =
            flush_denormal(sample * thicken.norm * db_to_lin(thicken.makeup_db - reduction));
        self.last.tanh()
    }
}

/// Thicken settings derived from Drive.
#[derive(Clone, Copy)]
struct Thicken {
    /// Scales the soft clip so full scale in reaches full scale out.
    norm: f32,
    ratio: f32,
    makeup_db: f32,
}

impl Thicken {
    fn new(drive_db: f32) -> Self {
        let gain = db_to_lin(drive_db);
        let amount = (drive_db / THICKEN_FULL_DRIVE_DB).clamp(0.0, 1.0);
        let (low, high) = THICKEN_RATIO_RANGE;
        let ratio = low + (high - low) * amount;
        let makeup_db =
            (-THICKEN_THRESHOLD_DB * (1.0 - 1.0 / ratio) / 2.0).min(THICKEN_MAX_MAKEUP_DB);
        Self {
            norm: 1.0 / gain.tanh(),
            ratio,
            makeup_db,
        }
    }
}

pub(super) struct Distortion {
    rate: f64,
    kind: u32,
    drive: f32,
    thicken: Thicken,
    tone: f64,
    bits: u32,
    downsample: u32,
    oversample: bool,
    output: SmoothedParam,
    mix: SmoothedParam,
    channels: [Channel; CHANNELS],
}

impl Distortion {
    pub(super) fn new() -> Self {
        let mut distortion = Self {
            rate: DEFAULT_SAMPLE_RATE,
            kind: SOFT,
            drive: db_to_lin(DRIVE_DEFAULT as f32),
            thicken: Thicken::new(DRIVE_DEFAULT as f32),
            tone: TONE_DEFAULT,
            bits: FULL_BITS,
            downsample: 1,
            oversample: true,
            output: SmoothedParam::new(1.0),
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            channels: [Channel::new(); CHANNELS],
        };
        distortion.update();
        distortion
    }

    fn update(&mut self) {
        let tone = Coeffs::low_pass(self.tone, 0.707, self.rate);
        for channel in &mut self.channels {
            channel.up.set(self.rate * 2.0);
            channel.down.set(self.rate * 2.0);
            channel.tone.set(tone);
            channel.dc.set_rate(self.rate);
            channel
                .glue
                .set(THICKEN_ATTACK_MS, THICKEN_RELEASE_MS, self.rate);
        }
    }
}

impl Effect for Distortion {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.rate = sample_rate;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.up.reset();
            channel.down.reset();
            channel.tone.reset();
            channel.dc.reset();
            channel.held = 0.0;
            channel.counter = 0;
            channel.glue.reset();
            channel.last = 0.0;
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SHAPE => self.kind = value.clamp(0.0, f64::from(THICKEN)).round() as u32,
            DRIVE => {
                let drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1) as f32;
                self.drive = db_to_lin(drive_db);
                self.thicken = Thicken::new(drive_db);
            }
            TONE => {
                self.tone = value.clamp(TONE_RANGE.0, TONE_RANGE.1);
                self.update();
            }
            BITS => self.bits = value.clamp(BITS_RANGE.0, BITS_RANGE.1).round() as u32,
            DOWNSAMPLE => {
                self.downsample =
                    value.clamp(DOWNSAMPLE_RANGE.0, DOWNSAMPLE_RANGE.1).round() as u32;
            }
            OVERSAMPLE => self.oversample = is_on(value),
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
        let levels = (1_u32 << (self.bits.clamp(1, FULL_BITS) - 1)) as f32;
        let crush = self.bits < FULL_BITS;
        let open_tone = self.tone >= TONE_OPEN;
        for (channel, (input, output)) in inputs.into_iter().zip(outputs).enumerate() {
            let state = &mut self.channels[channel];
            for (frame, (dry, out)) in input.iter().zip(output.iter_mut()).enumerate() {
                let output_now = self.output.peek(frame);
                let mix_now = self.mix.peek(frame);
                let driven = dry * self.drive;
                let mut wet = if self.kind == OFF {
                    *dry
                } else if self.oversample {
                    let first = shape(self.kind, state.up.process(driven * 2.0));
                    let second = shape(self.kind, state.up.process(0.0));
                    state.down.process(first);
                    state.down.process(second)
                } else {
                    shape(self.kind, driven)
                };
                if self.kind == TUBE {
                    wet = state.dc.process(wet);
                }
                if self.kind == THICKEN {
                    wet = state.glue(wet, &self.thicken);
                }
                if crush {
                    wet = (wet * levels).round() / levels;
                }
                if self.downsample > 1 {
                    if state.counter == 0 {
                        state.held = wet;
                    }
                    state.counter = (state.counter + 1) % self.downsample;
                    wet = state.held;
                }
                if !open_tone {
                    wet = state.tone.process(wet);
                }
                *out = dry * (1.0 - mix_now) + wet * output_now * mix_now;
            }
        }
        self.output.advance(inputs[0].len());
        self.mix.advance(inputs[0].len());
    }
}
