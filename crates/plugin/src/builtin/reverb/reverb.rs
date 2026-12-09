//! The reverb processor: eight damped comb filters in parallel and four
//! all-passes in series per channel. The input of every comb is scaled so the
//! wet level does not move with the decay time.

use super::config::*;
use crate::builtin::dsp::{DelayLine, MS_PER_SECOND, SmoothedParam, flush_denormal, ms_to_frames};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, ms_linear_param, ms_param,
    percent_param,
};
use crate::builtin::factory::BuiltinFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the reverb.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(REVERB_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Reverb::new()))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        percent_param(SIZE, SIZE_NAME, SIZE_RANGE, SIZE_DEFAULT),
        ms_param(DECAY, DECAY_NAME, DECAY_RANGE, DECAY_DEFAULT),
        percent_param(DAMPING, DAMPING_NAME, DAMPING_RANGE, DAMPING_DEFAULT),
        ms_linear_param(PREDELAY, PREDELAY_NAME, PREDELAY_RANGE, PREDELAY_DEFAULT),
        percent_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

#[derive(Default)]
struct Comb {
    buffer: Vec<f32>,
    position: usize,
    length: usize,
    base: usize,
    filtered: f32,
    feedback: f32,
    gain: f32,
}

impl Comb {
    fn allocate(&mut self, base: usize, capacity: usize) {
        self.buffer = vec![0.0; capacity.max(2)];
        self.base = base;
        self.position = 0;
        self.filtered = 0.0;
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.filtered = 0.0;
    }

    fn set(&mut self, length: usize, decay_seconds: f64, rate: f64) {
        self.length = length.clamp(1, self.buffer.len().max(1));
        if self.position >= self.length {
            self.position = 0;
        }
        let loop_seconds = self.length as f64 / rate;
        let feedback = 10.0_f64.powf(-3.0 * loop_seconds / decay_seconds);
        self.feedback = feedback as f32;
        self.gain = (1.0 - feedback * feedback).max(0.0).sqrt() as f32;
    }

    #[inline]
    fn process(&mut self, input: f32, damping: f32) -> f32 {
        let output = self.buffer[self.position];
        self.filtered = flush_denormal(output * (1.0 - damping) + self.filtered * damping);
        self.buffer[self.position] = input * self.gain + self.filtered * self.feedback;
        self.position += 1;
        if self.position >= self.length {
            self.position = 0;
        }
        output
    }
}

#[derive(Default)]
struct Allpass {
    buffer: Vec<f32>,
    position: usize,
}

impl Allpass {
    fn allocate(&mut self, length: usize) {
        self.buffer = vec![0.0; length.max(2)];
        self.position = 0;
    }

    /// Schroeder all-pass, flat in magnitude.
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.position];
        let stored = flush_denormal(input + delayed * ALLPASS_FEEDBACK);
        self.buffer[self.position] = stored;
        self.position += 1;
        if self.position >= self.buffer.len() {
            self.position = 0;
        }
        delayed - stored * ALLPASS_FEEDBACK
    }
}

#[derive(Default)]
struct Channel {
    combs: [Comb; 8],
    allpasses: [Allpass; 4],
}

pub(super) struct Reverb {
    rate: f64,
    size: f64,
    decay_ms: f64,
    damping: f32,
    predelay_ms: f64,
    predelay: usize,
    width: f32,
    mix: SmoothedParam,
    pre: DelayLine,
    channels: [Channel; CHANNELS],
}

impl Reverb {
    pub(super) fn new() -> Self {
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            size: SIZE_DEFAULT,
            decay_ms: DECAY_DEFAULT,
            damping: (DAMPING_DEFAULT as f32) * DAMPING_MAX_COEF,
            predelay_ms: PREDELAY_DEFAULT,
            predelay: 0,
            width: WIDTH_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            pre: DelayLine::default(),
            channels: [Channel::default(), Channel::default()],
        }
    }

    fn update(&mut self) {
        let size_scale = SIZE_SCALE_MIN + self.size;
        let decay = self.decay_ms / MS_PER_SECOND;
        for channel in &mut self.channels {
            for comb in &mut channel.combs {
                let length = (comb.base as f64 * size_scale).round() as usize;
                comb.set(length, decay, self.rate);
            }
        }
        self.predelay =
            ms_to_frames(self.predelay_ms, self.rate).min(self.pre.capacity().saturating_sub(1));
    }
}

impl Effect for Reverb {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.rate = sample_rate;
        let rate_scale = sample_rate / TUNING_RATE;
        for (index, channel) in self.channels.iter_mut().enumerate() {
            let spread = STEREO_SPREAD * index;
            for (comb, length) in channel.combs.iter_mut().zip(COMB_LENGTHS) {
                let base = ((length + spread) as f64 * rate_scale).round() as usize;
                let capacity = (base as f64 * SIZE_SCALE_MAX).ceil() as usize;
                comb.allocate(base, capacity);
            }
            for (allpass, length) in channel.allpasses.iter_mut().zip(ALLPASS_LENGTHS) {
                allpass.allocate(((length + spread) as f64 * rate_scale).round() as usize);
            }
        }
        self.pre
            .allocate(ms_to_frames(PREDELAY_RANGE.1, sample_rate) + 2);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.pre.clear();
        for channel in &mut self.channels {
            channel.combs.iter_mut().for_each(Comb::clear);
            for allpass in &mut channel.allpasses {
                allpass.buffer.fill(0.0);
            }
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SIZE => self.size = value.clamp(SIZE_RANGE.0, SIZE_RANGE.1),
            DECAY => self.decay_ms = value.clamp(DECAY_RANGE.0, DECAY_RANGE.1),
            DAMPING => {
                self.damping =
                    value.clamp(DAMPING_RANGE.0, DAMPING_RANGE.1) as f32 * DAMPING_MAX_COEF;
            }
            PREDELAY => self.predelay_ms = value.clamp(PREDELAY_RANGE.0, PREDELAY_RANGE.1),
            WIDTH => self.width = value.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1) as f32,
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
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let comb_count = COMB_LENGTHS.len() as f32;
        let norm = 1.0 / comb_count.sqrt();
        let near = self.width / 2.0 + 0.5;
        let far = (1.0 - self.width) / 2.0;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let mix_now = self.mix.peek(frame);
            let mono = (left + right) * 0.5;
            self.pre.push(mono);
            let fed = self.pre.read(self.predelay + 1);
            let mut wet = [0.0_f32; CHANNELS];
            for (channel, wet) in self.channels.iter_mut().zip(&mut wet) {
                let mut sum = 0.0;
                for comb in &mut channel.combs {
                    sum += comb.process(fed, self.damping);
                }
                let mut tail = sum * norm;
                for allpass in &mut channel.allpasses {
                    tail = allpass.process(tail);
                }
                *wet = tail;
            }
            let (wet_left, wet_right) =
                (wet[0] * near + wet[1] * far, wet[1] * near + wet[0] * far);
            out_left[frame] = left * (1.0 - mix_now) + wet_left * mix_now;
            out_right[frame] = right * (1.0 - mix_now) + wet_right * mix_now;
        }
        self.mix.advance(in_left.len());
    }
}
