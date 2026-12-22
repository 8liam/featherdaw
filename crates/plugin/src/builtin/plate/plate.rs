//! The plate processor. The input is summed to mono, held back by the
//! predelay, band limited and smeared by four all-passes, then fed into a
//! tank of two halves that feed each other in a figure-8. Each half swings
//! its first all-pass with a slow LFO, so the tail never rings on fixed
//! modes. Taps spread over both halves give each side its own blend.
//!
//! The decay gain of a stretch of the tank follows from its length, so
//! the tail falls 60 dB over the decay time at any rate. Damping is a
//! one-pole low-pass in each half.

use super::config::*;
use crate::builtin::display::config::LN_1000;
use crate::builtin::dsp::{
    Allpass, DelayLine, Lfo, MS_PER_SECOND, SmoothedParam, flush_denormal, ms_to_frames,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, metered_effect_factory, ms_linear_param,
    ms_param, percent_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(PLATE_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Plate::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        ms_linear_param(PREDELAY, PREDELAY_NAME, PREDELAY_RANGE, PREDELAY_DEFAULT),
        ms_param(DECAY, DECAY_NAME, DECAY_RANGE, DECAY_DEFAULT),
        percent_param(DAMPING, DAMPING_NAME, DAMPING_RANGE, DAMPING_DEFAULT),
        percent_param(
            MODULATION,
            MODULATION_NAME,
            MODULATION_RANGE,
            MODULATION_DEFAULT,
        ),
        percent_param(WIDTH, WIDTH_NAME, WIDTH_RANGE, WIDTH_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// Gain of a stretch of `frames` at `rate` for a tail of `seconds`.
fn stretch_gain(frames: f64, rate: f64, seconds: f64) -> f32 {
    (-LN_1000 * frames / (rate * seconds.max(f64::EPSILON))).exp() as f32
}

/// One half of the tank, sized for the current rate.
#[derive(Default)]
struct Half {
    swung: Allpass,
    first: DelayLine,
    settled: Allpass,
    second: DelayLine,
    damped: f32,
    lengths: [usize; 4],
    /// Decay gains after the first and the second delay.
    gains: [f32; 2],
}

impl Half {
    fn allocate(&mut self, tuning: HalfTuning, scale: f64, swing: f64) {
        let frames = |length: usize| (length as f64 * scale).round().max(1.0) as usize;
        self.lengths = [
            frames(tuning.swung),
            frames(tuning.first),
            frames(tuning.settled),
            frames(tuning.second),
        ];
        let [swung, first, settled, second] = self.lengths;
        self.swung.allocate(swung + swing.ceil() as usize + 1);
        self.first.allocate(first + 1);
        self.settled.allocate(settled);
        self.second.allocate(second + 1);
    }

    fn clear(&mut self) {
        self.swung.clear();
        self.first.clear();
        self.settled.clear();
        self.second.clear();
        self.damped = 0.0;
    }

    fn set_decay(&mut self, rate: f64, seconds: f64) {
        let [swung, first, settled, second] = self.lengths.map(|length| length as f64);
        self.gains = [
            stretch_gain(swung + first, rate, seconds),
            stretch_gain(settled + second, rate, seconds),
        ];
    }

    /// One frame: `input` in, the half's output out. `swing` is the
    /// first all-pass's offset in frames.
    #[inline]
    fn process(&mut self, input: f32, swing: f32, damping: f32) -> f32 {
        let [swung, first, settled, second] = self.lengths;
        let smeared = self.swung.process(input, SWUNG_GAIN, swung as f32 + swing);
        let delayed = self.first.read(first);
        self.first.push(smeared);
        self.damped = flush_denormal(delayed * (1.0 - damping) + self.damped * damping);
        let settled_out =
            self.settled
                .process_at(self.damped * self.gains[0], SETTLED_GAIN, settled);
        let out = self.second.read(second);
        self.second.push(settled_out);
        out * self.gains[1]
    }

    #[inline]
    fn tap(&self, line: Line, frames: usize) -> f32 {
        match line {
            Line::First => self.first.read(frames),
            Line::Settled => self.settled.tap(frames),
            Line::Second => self.second.read(frames),
        }
    }
}

pub(super) struct Plate {
    rate: f64,
    predelay_ms: f64,
    predelay: usize,
    decay_ms: f64,
    damping: f32,
    modulation: f32,
    /// Swing in frames at full modulation, at the current rate.
    swing: f32,
    width: f32,
    mix: SmoothedParam,
    lfo: Lfo,
    pre: DelayLine,
    band: f32,
    diffusers: [Allpass; 4],
    diffuser_lengths: [usize; 4],
    halves: [Half; 2],
    /// Last output of each half, fed into the other.
    returns: [f32; 2],
    /// Output taps in frames at the current rate.
    taps: [[(usize, Line, usize, f32); 7]; CHANNELS],
}

#[cfg(test)]
impl Plate {
    /// Whether every value the predelay, diffusers and tank hold is exactly
    /// zero: what silence after a tail must leave, so it costs no denormal
    /// math.
    pub(super) fn is_settled(&self) -> bool {
        let zero = |samples: &[f32]| samples.iter().all(|sample| *sample == 0.0);
        let diffusers = self.diffusers.iter().all(|stage| zero(stage.samples()));
        let halves = self.halves.iter().all(|half| {
            zero(half.swung.samples())
                && zero(half.first.samples())
                && zero(half.settled.samples())
                && zero(half.second.samples())
                && half.damped == 0.0
        });
        zero(self.pre.samples()) && self.band == 0.0 && diffusers && halves && zero(&self.returns)
    }
}

impl Plate {
    pub(super) fn new() -> Self {
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            predelay_ms: PREDELAY_DEFAULT,
            predelay: 0,
            decay_ms: DECAY_DEFAULT,
            damping: DAMPING_DEFAULT as f32 * DAMPING_MAX_COEF,
            modulation: MODULATION_DEFAULT as f32,
            swing: 0.0,
            width: WIDTH_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            lfo: Lfo::default(),
            pre: DelayLine::default(),
            band: 0.0,
            diffusers: Default::default(),
            diffuser_lengths: [1; 4],
            halves: Default::default(),
            returns: [0.0; 2],
            taps: TAPS,
        }
    }

    fn update(&mut self) {
        let seconds = self.decay_ms / MS_PER_SECOND;
        for half in &mut self.halves {
            half.set_decay(self.rate, seconds);
        }
        let room = self.pre.capacity().saturating_sub(1);
        self.predelay = ms_to_frames(self.predelay_ms, self.rate).min(room);
    }
}

impl Effect for Plate {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        let scale = sample_rate / TUNING_RATE;
        let swing = SWING_FRAMES * scale;
        self.swing = swing as f32;
        for (half, tuning) in self.halves.iter_mut().zip(HALVES) {
            half.allocate(tuning, scale, swing);
        }
        for ((diffuser, length), (tuning, _)) in self
            .diffusers
            .iter_mut()
            .zip(&mut self.diffuser_lengths)
            .zip(INPUT_DIFFUSERS)
        {
            *length = (tuning as f64 * scale).round().max(1.0) as usize;
            diffuser.allocate(*length);
        }
        self.taps = TAPS.map(|side| {
            side.map(|(half, line, frames, sign)| {
                (
                    half,
                    line,
                    (frames as f64 * scale).round().max(1.0) as usize,
                    sign,
                )
            })
        });
        self.pre
            .allocate(ms_to_frames(PREDELAY_RANGE.1, sample_rate) + 2);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.pre.clear();
        self.lfo.reset();
        self.band = 0.0;
        self.returns = [0.0; 2];
        self.diffusers.iter_mut().for_each(Allpass::clear);
        self.halves.iter_mut().for_each(Half::clear);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            PREDELAY => self.predelay_ms = value.clamp(PREDELAY_RANGE.0, PREDELAY_RANGE.1),
            DECAY => self.decay_ms = value.clamp(DECAY_RANGE.0, DECAY_RANGE.1),
            DAMPING => {
                self.damping =
                    value.clamp(DAMPING_RANGE.0, DAMPING_RANGE.1) as f32 * DAMPING_MAX_COEF;
            }
            MODULATION => {
                self.modulation = value.clamp(MODULATION_RANGE.0, MODULATION_RANGE.1) as f32;
            }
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
        let swing = self.swing * self.modulation;
        let step = (SWING_HZ / self.rate) as f32;
        let mut smeared = [0.0_f32; CHUNK];
        for start in (0..in_left.len()).step_by(CHUNK) {
            let end = (start + CHUNK).min(in_left.len());
            let smeared = &mut smeared[..end - start];
            // The input side never hears the tank, so a chunk of it is
            // smeared first, one diffuser at a time.
            for ((smeared, left), right) in smeared
                .iter_mut()
                .zip(&in_left[start..end])
                .zip(&in_right[start..end])
            {
                self.pre.push((left + right) * 0.5);
                let held = self.pre.read(self.predelay + 1);
                self.band = flush_denormal(self.band + BANDWIDTH * (held - self.band));
                *smeared = self.band;
            }
            for ((diffuser, &length), (_, gain)) in self
                .diffusers
                .iter_mut()
                .zip(&self.diffuser_lengths)
                .zip(INPUT_DIFFUSERS)
            {
                for sample in smeared.iter_mut() {
                    *sample = diffuser.process_at(*sample, gain, length);
                }
            }
            for (offset, &smeared) in smeared.iter().enumerate() {
                let frame = start + offset;
                let (left, right) = (in_left[frame], in_right[frame]);
                let (sin, cos) = self.lfo.sin_cos();
                let swings = [swing * sin, swing * cos];
                let [back_left, back_right] = self.returns;
                let [left_half, right_half] = &mut self.halves;
                self.returns = [
                    left_half.process(smeared + back_right, swings[0], self.damping),
                    right_half.process(smeared + back_left, swings[1], self.damping),
                ];
                self.lfo.advance(step);
                let wet = self.taps.map(|side| {
                    side.iter()
                        .map(|(half, line, frames, sign)| {
                            self.halves[*half].tap(*line, *frames) * sign
                        })
                        .sum::<f32>()
                        * OUTPUT_GAIN
                });
                let mid = (wet[0] + wet[1]) * 0.5;
                let side = (wet[0] - wet[1]) * 0.5 * self.width;
                let mix = self.mix.peek(frame);
                out_left[frame] = left * (1.0 - mix) + (mid + side) * mix;
                out_right[frame] = right * (1.0 - mix) + (mid - side) * mix;
            }
        }
        self.mix.advance(in_left.len());
    }
}
