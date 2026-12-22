//! The shimmer processor. Each side's input runs through four all-pass
//! diffusers into an eight-line feedback delay network, mixed by a
//! Hadamard matrix: left feeds the even lines, right the odd ones. Every
//! line swings slowly, at its own phase, and loses level by its length so
//! the tail falls 60 dB over the decay time. The input of every line is
//! scaled so the wet level does not move with the decay.
//!
//! The wet signal of each side is pitch-shifted by a two-tap delay-line
//! shifter, band limited, soft clipped and fed back into the hall's
//! input. Each trip through the hall shifts it again, so the tail climbs
//! (or falls) in steps. The band limit lets the shifted energy leave the
//! loop instead of circling forever.
//!
//! Freeze makes the lines lossless, shuts the input and the shifted
//! return, turns damping off and stops the swing on whole frames, so no
//! interpolation dulls it: the hall holds what it has.

use super::config::*;
use crate::builtin::display::config::LN_1000;
use crate::builtin::dsp::{
    Allpass, Biquad, Coeffs, DelayLine, Lfo, MS_PER_SECOND, PhaseOffset, SmoothedParam, TapShifter,
    flush_denormal, ms_to_frames, one_pole_coef, phase_offset,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, is_on, metered_effect_factory, ms_param,
    percent_param, toggle_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(SHIMMER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Shimmer::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        percent_param(SIZE, SIZE_NAME, SIZE_RANGE, SIZE_DEFAULT),
        ms_param(DECAY, DECAY_NAME, DECAY_RANGE, DECAY_DEFAULT),
        ParamDescriptor::choice(PITCH, PITCH_NAME, &PITCH_LABELS, PITCH_DEFAULT),
        percent_param(AMOUNT, AMOUNT_NAME, AMOUNT_RANGE, AMOUNT_DEFAULT),
        toggle_param(FREEZE, FREEZE_NAME, false),
        percent_param(
            MODULATION,
            MODULATION_NAME,
            MODULATION_RANGE,
            MODULATION_DEFAULT,
        ),
        percent_param(DAMPING, DAMPING_NAME, DAMPING_RANGE, DAMPING_DEFAULT),
        percent_param(MIX, MIX_NAME, MIX_RANGE, MIX_DEFAULT),
    ]
}

/// Scale of the line lengths at `size`.
pub(super) fn size_scale(size: f64) -> f64 {
    SIZE_SCALE_MIN + (SIZE_SCALE_MAX - SIZE_SCALE_MIN) * size
}

/// An 8-point Hadamard mix in place, scaled to keep the energy.
#[inline]
fn hadamard(values: &mut [f32; LINES]) {
    let mut span = 1;
    while span < LINES {
        for start in (0..LINES).step_by(2 * span) {
            for index in start..start + span {
                let (a, b) = (values[index], values[index + span]);
                values[index] = a + b;
                values[index + span] = a - b;
            }
        }
        span *= 2;
    }
    for value in values.iter_mut() {
        *value *= MIX_SCALE;
    }
}

#[derive(Default)]
struct Line {
    delay: DelayLine,
    length: f32,
    damped: f32,
    feedback: f32,
    gain: f32,
    phase: PhaseOffset,
}

/// One side's shifted return: the wet history, the band limits and the
/// sample waiting to enter the hall.
struct Return {
    line: DelayLine,
    /// Low-passes before and after the shifter: before, an octave up never
    /// folds back below Nyquist; after, no fold-back image gets in.
    guard: Biquad,
    tone: Biquad,
    high: f32,
    back: f32,
}

impl Default for Return {
    fn default() -> Self {
        Self {
            line: DelayLine::default(),
            guard: Biquad::new(),
            tone: Biquad::new(),
            high: 0.0,
            back: 0.0,
        }
    }
}

impl Return {
    fn clear(&mut self) {
        self.line.clear();
        self.guard.reset();
        self.tone.reset();
        (self.high, self.back) = (0.0, 0.0);
    }
}

pub(super) struct Shimmer {
    rate: f64,
    size: f64,
    decay_ms: f64,
    pitch: usize,
    amount: f32,
    freeze: bool,
    modulation: f32,
    damping: f32,
    mix: SmoothedParam,
    /// Line swing in frames at full modulation.
    swing: f32,
    lfo: Lfo,
    diffusers: [[(Allpass, f32); 4]; CHANNELS],
    lines: [Line; LINES],
    returns: [Return; CHANNELS],
    taps: TapShifter,
    speed: f64,
    high_coef: f32,
}

#[cfg(test)]
impl Shimmer {
    /// Whether every value the diffusers, tank lines and returns hold is
    /// exactly zero: what silence after a tail must leave, so it costs no
    /// denormal math.
    pub(super) fn is_settled(&self) -> bool {
        let zero = |samples: &[f32]| samples.iter().all(|sample| *sample == 0.0);
        let diffusers = self
            .diffusers
            .iter()
            .flatten()
            .all(|(stage, _)| zero(stage.samples()));
        let lines = self
            .lines
            .iter()
            .all(|line| zero(line.delay.samples()) && line.damped == 0.0);
        let returns = self.returns.iter().all(|back| {
            zero(back.line.samples())
                && back.guard.state().iter().all(|value| *value == 0.0)
                && back.tone.state().iter().all(|value| *value == 0.0)
                && back.high == 0.0
                && back.back == 0.0
        });
        diffusers && lines && returns
    }
}

impl Shimmer {
    pub(super) fn new() -> Self {
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            size: SIZE_DEFAULT,
            decay_ms: DECAY_DEFAULT,
            pitch: PITCH_DEFAULT,
            amount: AMOUNT_DEFAULT as f32,
            freeze: false,
            modulation: MODULATION_DEFAULT as f32,
            damping: DAMPING_DEFAULT as f32 * DAMPING_MAX_COEF,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            swing: 0.0,
            lfo: Lfo::default(),
            diffusers: Default::default(),
            lines: std::array::from_fn(|index| Line {
                phase: phase_offset(index as f32 / LINES as f32),
                ..Line::default()
            }),
            returns: Default::default(),
            taps: TapShifter::default(),
            speed: 0.0,
            high_coef: 0.0,
        }
    }

    fn update(&mut self) {
        let scale = size_scale(self.size);
        let seconds = self.decay_ms / MS_PER_SECOND;
        for (line, ms) in self.lines.iter_mut().zip(LINE_MS) {
            let room = line.delay.capacity().saturating_sub(1).max(1);
            let frames = (ms * scale / MS_PER_SECOND * self.rate).min(room as f64);
            line.length = (frames as f32).max(1.0);
            if self.freeze {
                (line.feedback, line.gain) = (1.0, 0.0);
            } else {
                let feedback = (-LN_1000 * frames / (self.rate * seconds)).exp();
                line.feedback = feedback as f32;
                line.gain = (1.0 - feedback * feedback).max(0.0).sqrt() as f32;
            }
        }
        let semitones = PITCH_SEMITONES[self.pitch];
        self.speed = self
            .taps
            .speed(2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE));
    }

    fn clear_returns(&mut self) {
        self.returns.iter_mut().for_each(Return::clear);
        self.taps.reset();
    }
}

impl Effect for Shimmer {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        self.mix.set_rate(sample_rate);
        self.mix.snap();
        self.swing = (SWING_MS / MS_PER_SECOND * sample_rate) as f32;
        for (side, lengths) in self.diffusers.iter_mut().zip(DIFFUSER_MS) {
            for ((diffuser, length), ms) in side.iter_mut().zip(lengths) {
                let frames = ms_to_frames(ms, sample_rate).max(1);
                diffuser.allocate(frames);
                *length = frames as f32;
            }
        }
        for (line, ms) in self.lines.iter_mut().zip(LINE_MS) {
            line.delay
                .allocate(ms_to_frames(ms * SIZE_SCALE_MAX + SWING_ROOM_MS, sample_rate) + 2);
        }
        let window = ms_to_frames(WINDOW_MS, sample_rate);
        self.taps.set_half(window / 2);
        let guard = Coeffs::low_pass(RETURN_LOW_PASS_HZ, RETURN_Q, sample_rate);
        for back in &mut self.returns {
            back.line.allocate(window + WINDOW_ROOM);
            back.guard.set(guard);
            back.tone.set(guard);
        }
        self.high_coef = one_pole_coef(RETURN_HIGH_PASS_HZ, sample_rate);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lfo.reset();
        for (diffuser, _) in self.diffusers.iter_mut().flatten() {
            diffuser.clear();
        }
        for line in &mut self.lines {
            line.delay.clear();
            line.damped = 0.0;
        }
        self.clear_returns();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SIZE => self.size = value.clamp(SIZE_RANGE.0, SIZE_RANGE.1),
            DECAY => self.decay_ms = value.clamp(DECAY_RANGE.0, DECAY_RANGE.1),
            PITCH => {
                self.pitch = (value.round().max(0.0) as usize).min(PITCH_SEMITONES.len() - 1);
            }
            AMOUNT => {
                let amount = value.clamp(AMOUNT_RANGE.0, AMOUNT_RANGE.1) as f32;
                if amount > 0.0 && self.amount <= 0.0 {
                    self.clear_returns();
                }
                self.amount = amount;
            }
            FREEZE => self.freeze = is_on(value),
            MODULATION => {
                self.modulation = value.clamp(MODULATION_RANGE.0, MODULATION_RANGE.1) as f32;
            }
            DAMPING => {
                self.damping =
                    value.clamp(DAMPING_RANGE.0, DAMPING_RANGE.1) as f32 * DAMPING_MAX_COEF;
            }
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
        let damping = if self.freeze { 0.0 } else { self.damping };
        let shifting = self.amount > 0.0 && !self.freeze;
        let return_gain = self.amount * RETURN_GAIN;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let mut fed = [*left, *right];
            for ((side, sample), back) in self.diffusers.iter_mut().zip(&mut fed).zip(&self.returns)
            {
                if shifting {
                    *sample += back.back;
                }
                for (diffuser, length) in side.iter_mut() {
                    *sample = diffuser.process(*sample, DIFFUSER_GAIN, *length);
                }
            }
            let lfo = self.lfo.sin_cos();
            let mut taps = [0.0_f32; LINES];
            for (line, tap) in self.lines.iter_mut().zip(&mut taps) {
                let mut swung = line.length + swing * 0.5 * (1.0 + line.phase.sine(lfo));
                if self.freeze {
                    // Whole frames: interpolation would dull the held tail.
                    swung = swung.round();
                }
                let out = line.delay.read_frac(swung);
                line.damped = flush_denormal(out * (1.0 - damping) + line.damped * damping);
                *tap = line.damped;
            }
            let mut wet = [0.0_f32; CHANNELS];
            for (index, tap) in taps.iter().enumerate() {
                let sign = if index & 2 == 0 { 1.0 } else { -1.0 };
                wet[index % CHANNELS] += tap * sign;
            }
            let wet = wet.map(|sum| sum * OUTPUT_GAIN);
            let mut mixed = taps;
            for (value, line) in mixed.iter_mut().zip(&self.lines) {
                *value *= line.feedback;
            }
            hadamard(&mut mixed);
            for (index, (line, value)) in self.lines.iter_mut().zip(mixed).enumerate() {
                line.delay
                    .push(flush_denormal(value + fed[index % CHANNELS] * line.gain));
            }
            if shifting {
                for (back, sample) in self.returns.iter_mut().zip(wet) {
                    let guarded = back.guard.process(sample);
                    back.line.push(guarded);
                }
                let taps = self.taps.taps();
                for back in &mut self.returns {
                    let shifted = back.tone.process(taps.read(&back.line));
                    back.high = flush_denormal(
                        back.high * self.high_coef + shifted * (1.0 - self.high_coef),
                    );
                    back.back = flush_denormal((shifted - back.high).tanh() * return_gain);
                }
                self.taps.advance(self.speed);
            }
            if !self.freeze {
                self.lfo.advance(step);
            }
            let mix = self.mix.peek(frame);
            out_left[frame] = left * (1.0 - mix) + wet[0] * mix;
            out_right[frame] = right * (1.0 - mix) + wet[1] * mix;
        }
        for back in &mut self.returns {
            back.guard.flush(f64::from(FILTER_FLOOR));
            back.tone.flush(f64::from(FILTER_FLOOR));
        }
        self.mix.advance(in_left.len());
    }
}
