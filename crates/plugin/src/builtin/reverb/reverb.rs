//! The reverb processor: eight damped comb filters in parallel and four
//! all-passes in series per channel, after a predelay and beside a set of
//! early reflection taps. The input of every comb is scaled so the wet level
//! does not move with the decay time.
//!
//! Cloud mode swaps the combs for a sixteen-line feedback delay network.
//! Shimmer pitch-shifts the tail, band-limits it and feeds it back into
//! either engine. The band limit lets shifted energy leave the loop: up
//! past the low-pass, or down past the high-pass, where a pitch shifter
//! would otherwise keep DC circling forever.

use super::cloud::{Cloud, CloudFrame};
use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, DelayLine, Lfo, MS_PER_SECOND, NOTE_LABELS, PhaseOffset, SmoothedParam,
    TapShifter, flush_denormal, ms_to_frames, note_index, note_seconds, one_pole_coef,
    phase_offset,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, effect_factory, hz_param, is_on,
    metered_effect_factory, ms_linear_param, ms_param, number_param, percent_param, toggle_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry of the reverb.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    effect_factory(REVERB_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Reverb::new()))
    })
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(REVERB_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Reverb::new(), meter))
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
        ParamDescriptor::choice(
            PREDELAY_SYNC,
            PREDELAY_SYNC_NAME,
            &NOTE_LABELS,
            PREDELAY_SYNC_DEFAULT,
        ),
        percent_param(
            DIFFUSION,
            DIFFUSION_NAME,
            DIFFUSION_RANGE,
            DIFFUSION_DEFAULT,
        ),
        percent_param(
            MOD_DEPTH,
            MOD_DEPTH_NAME,
            MOD_DEPTH_RANGE,
            MOD_DEPTH_DEFAULT,
        ),
        hz_param(MOD_RATE, MOD_RATE_NAME, MOD_RATE_RANGE, MOD_RATE_DEFAULT),
        percent_param(
            LOW_DAMPING,
            LOW_DAMPING_NAME,
            LOW_DAMPING_RANGE,
            LOW_DAMPING_DEFAULT,
        ),
        percent_param(EARLY, EARLY_NAME, EARLY_RANGE, EARLY_DEFAULT),
        percent_param(LATE, LATE_NAME, LATE_RANGE, LATE_DEFAULT),
        toggle_param(FREEZE, FREEZE_NAME, false),
        number_param(
            DECAY_SCALE,
            DECAY_SCALE_NAME,
            DECAY_SCALE_RANGE,
            DECAY_SCALE_DEFAULT,
        ),
        percent_param(SHIMMER, SHIMMER_NAME, SHIMMER_RANGE, SHIMMER_DEFAULT),
        ParamDescriptor::choice(
            SHIMMER_PITCH,
            SHIMMER_PITCH_NAME,
            &SHIMMER_PITCH_LABELS,
            SHIMMER_PITCH_DEFAULT,
        ),
        ParamDescriptor::choice(MODE, MODE_NAME, &MODE_LABELS, MODE_DEFAULT),
    ]
}

/// What the combs of one frame share.
#[derive(Clone, Copy)]
struct Loop {
    damping: f32,
    /// Share of the low band removed per pass, zero when off.
    low_damping: f32,
    low_coef: f32,
}

#[derive(Default)]
struct Comb {
    buffer: Vec<f32>,
    position: usize,
    length: usize,
    base: usize,
    filtered: f32,
    low: f32,
    feedback: f32,
    gain: f32,
}

impl Comb {
    fn allocate(&mut self, base: usize, capacity: usize) {
        self.buffer = vec![0.0; capacity.max(2)];
        self.base = base;
        self.position = 0;
        self.filtered = 0.0;
        self.low = 0.0;
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.filtered = 0.0;
        self.low = 0.0;
    }

    fn set(&mut self, length: usize, decay_seconds: f64, rate: f64, freeze: bool) {
        self.length = length.clamp(1, self.buffer.len().max(1));
        if self.position >= self.length {
            self.position = 0;
        }
        if freeze {
            self.feedback = 1.0;
            self.gain = 0.0;
            return;
        }
        let loop_seconds = self.length as f64 / rate;
        let feedback = 10.0_f64.powf(-3.0 * loop_seconds / decay_seconds);
        self.feedback = feedback as f32;
        self.gain = (1.0 - feedback * feedback).max(0.0).sqrt() as f32;
    }

    /// The sample written `delay` frames ago, `delay` from 1 to the length,
    /// with linear interpolation.
    #[inline]
    fn read(&self, delay: f32) -> f32 {
        let length = self.length;
        let whole = (delay as usize).clamp(1, length);
        let frac = delay - whole as f32;
        // `position < length` and both offsets are at least 1, so one
        // subtraction wraps them: cheaper than `%` per sample.
        let wrap = |index: usize| {
            if index >= length {
                index - length
            } else {
                index
            }
        };
        let near = self.buffer[wrap(self.position + length - whole)];
        let far = self.buffer[wrap(self.position + length - (whole + 1).min(length))];
        near + (far - near) * frac
    }

    /// One frame. `swing` shortens the loop by that many frames (modulation).
    #[inline]
    fn process(&mut self, input: f32, shared: Loop, swing: f32) -> f32 {
        let output = if swing > 0.0 {
            self.read(self.length as f32 - swing)
        } else {
            self.buffer[self.position]
        };
        self.filtered =
            flush_denormal(output * (1.0 - shared.damping) + self.filtered * shared.damping);
        let mut kept = self.filtered;
        if shared.low_damping > 0.0 {
            self.low = flush_denormal(self.low * shared.low_coef + kept * (1.0 - shared.low_coef));
            kept -= self.low * shared.low_damping;
        }
        self.buffer[self.position] = input * self.gain + kept * self.feedback;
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
    fn process(&mut self, input: f32, feedback: f32) -> f32 {
        let delayed = self.buffer[self.position];
        let stored = flush_denormal(input + delayed * feedback);
        self.buffer[self.position] = stored;
        self.position += 1;
        if self.position >= self.buffer.len() {
            self.position = 0;
        }
        delayed - stored * feedback
    }
}

#[derive(Default)]
struct Channel {
    combs: [Comb; 8],
    /// Where each comb's swing sits on the shared LFO cycle.
    phases: [PhaseOffset; 8],
    allpasses: [Allpass; 4],
    /// Early reflection taps: frames after the predelay and gain.
    taps: [(usize, f32); 6],
    shimmer: Shimmer,
}

/// One channel's shimmer return: the tail's history, the band-limit
/// filters and the shifted sample waiting to enter the loop.
struct Shimmer {
    line: DelayLine,
    /// Low-passes before and after the shifter. Before, an octave up never
    /// folds back below Nyquist; after, no fold-back image re-enters.
    guard: Biquad,
    tone: Biquad,
    high: f32,
    back: f32,
}

impl Default for Shimmer {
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

impl Channel {
    /// A channel whose combs swing at offsets spread evenly over one cycle
    /// with those of the other channels.
    fn new(index: usize) -> Self {
        let comb_count = COMB_LENGTHS.len() as f32;
        Self {
            phases: std::array::from_fn(|comb| {
                phase_offset((comb * CHANNELS + index) as f32 / (comb_count * 2.0))
            }),
            ..Self::default()
        }
    }
}

pub(super) struct Reverb {
    rate: f64,
    tempo: f64,
    size: f64,
    decay_ms: f64,
    damping: f32,
    predelay_ms: f64,
    predelay_sync: usize,
    predelay: usize,
    width: f32,
    mix: SmoothedParam,
    diffusion: f32,
    mod_depth: f64,
    mod_rate: f64,
    /// Comb swing in frames at the current depth.
    swing: f32,
    lfo: Lfo,
    low_damping: f32,
    low_coef: f32,
    early: f32,
    late: f32,
    freeze: bool,
    decay_scale: f64,
    /// Loop gain of the shimmer return, zero when off.
    shimmer: f32,
    shimmer_pitch: usize,
    shimmer_taps: TapShifter,
    shimmer_speed: f64,
    shimmer_high_coef: f32,
    mode: usize,
    cloud: Cloud,
    pre: DelayLine,
    channels: [Channel; CHANNELS],
}

impl Reverb {
    pub(super) fn new() -> Self {
        Self {
            rate: DEFAULT_SAMPLE_RATE,
            tempo: 0.0,
            size: SIZE_DEFAULT,
            decay_ms: DECAY_DEFAULT,
            damping: (DAMPING_DEFAULT as f32) * DAMPING_MAX_COEF,
            predelay_ms: PREDELAY_DEFAULT,
            predelay_sync: PREDELAY_SYNC_DEFAULT,
            predelay: 0,
            width: WIDTH_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            diffusion: DIFFUSION_DEFAULT as f32,
            mod_depth: MOD_DEPTH_DEFAULT,
            mod_rate: MOD_RATE_DEFAULT,
            swing: 0.0,
            lfo: Lfo::default(),
            low_damping: LOW_DAMPING_DEFAULT as f32,
            low_coef: 0.0,
            early: EARLY_DEFAULT as f32,
            late: LATE_DEFAULT as f32,
            freeze: false,
            decay_scale: DECAY_SCALE_DEFAULT,
            shimmer: SHIMMER_DEFAULT as f32,
            shimmer_pitch: SHIMMER_PITCH_DEFAULT,
            shimmer_taps: TapShifter::default(),
            shimmer_speed: 0.0,
            shimmer_high_coef: 0.0,
            mode: MODE_DEFAULT,
            cloud: Cloud::default(),
            pre: DelayLine::default(),
            channels: std::array::from_fn(Channel::new),
        }
    }

    fn update(&mut self) {
        let size_scale = SIZE_SCALE_MIN + self.size;
        let decay = self.decay_ms * self.decay_scale / MS_PER_SECOND;
        for channel in &mut self.channels {
            for comb in &mut channel.combs {
                let length = (comb.base as f64 * size_scale).round() as usize;
                comb.set(length, decay, self.rate, self.freeze);
            }
        }
        let predelay_ms = note_seconds(self.predelay_sync, self.tempo)
            .map_or(self.predelay_ms, |seconds| seconds * MS_PER_SECOND);
        let room = self.pre.capacity().saturating_sub(1);
        let early_room = ms_to_frames(EARLY_MAX_MS, self.rate) + 1;
        self.predelay = ms_to_frames(predelay_ms, self.rate).min(room.saturating_sub(early_room));
        // Early taps grow with the size, around their lengths at size 0.5.
        let tap_scale = size_scale / (SIZE_SCALE_MIN + SIZE_DEFAULT);
        for (channel, taps) in self.channels.iter_mut().zip(EARLY_TAPS) {
            for (tap, (ms, gain)) in channel.taps.iter_mut().zip(taps) {
                *tap = (ms_to_frames(ms * tap_scale, self.rate).max(1), gain);
            }
        }
        self.swing = (self.mod_depth * MOD_SWING_MS / MS_PER_SECOND * self.rate) as f32;
        self.low_coef = one_pole_coef(LOW_DAMPING_HZ, self.rate);
        let cloud_swing = self
            .swing
            .max((CLOUD_SWING_MS / MS_PER_SECOND * self.rate) as f32);
        self.cloud
            .set(size_scale, decay, self.rate, self.freeze, cloud_swing);
        let guard = Coeffs::low_pass(SHIMMER_LOW_PASS_HZ, SHIMMER_LOW_PASS_Q, self.rate);
        for channel in &mut self.channels {
            channel.shimmer.guard.set(guard);
            channel.shimmer.tone.set(guard);
        }
        self.shimmer_high_coef = one_pole_coef(SHIMMER_HIGH_PASS_HZ, self.rate);
        let semitones = SHIMMER_PITCH_SEMITONES[self.shimmer_pitch];
        self.shimmer_speed = self
            .shimmer_taps
            .speed(2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE));
    }

    /// Clears the shimmer's pitch shifters.
    fn clear_shimmer(&mut self) {
        for channel in &mut self.channels {
            let shimmer = &mut channel.shimmer;
            shimmer.line.clear();
            shimmer.guard.reset();
            shimmer.tone.reset();
            (shimmer.high, shimmer.back) = (0.0, 0.0);
        }
        self.shimmer_taps.reset();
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
        let longest = PREDELAY_RANGE.1.max(PREDELAY_SYNC_MAX_MS) + EARLY_MAX_MS;
        self.pre.allocate(ms_to_frames(longest, sample_rate) + 4);
        let window = ms_to_frames(SHIMMER_WINDOW_MS, sample_rate);
        self.shimmer_taps.set_half(window / 2);
        for channel in &mut self.channels {
            channel.shimmer.line.allocate(window + SHIMMER_ROOM);
        }
        self.cloud.allocate(sample_rate);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.pre.clear();
        self.lfo.reset();
        self.cloud.clear();
        self.clear_shimmer();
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
            PREDELAY_SYNC => self.predelay_sync = note_index(value),
            DIFFUSION => {
                self.diffusion = value.clamp(DIFFUSION_RANGE.0, DIFFUSION_RANGE.1) as f32;
            }
            MOD_DEPTH => self.mod_depth = value.clamp(MOD_DEPTH_RANGE.0, MOD_DEPTH_RANGE.1),
            MOD_RATE => self.mod_rate = value.clamp(MOD_RATE_RANGE.0, MOD_RATE_RANGE.1),
            LOW_DAMPING => {
                self.low_damping =
                    value.clamp(LOW_DAMPING_RANGE.0, LOW_DAMPING_RANGE.1) as f32 * LOW_DAMPING_MAX;
            }
            EARLY => self.early = value.clamp(EARLY_RANGE.0, EARLY_RANGE.1) as f32,
            LATE => self.late = value.clamp(LATE_RANGE.0, LATE_RANGE.1) as f32,
            FREEZE => self.freeze = is_on(value),
            DECAY_SCALE => {
                self.decay_scale = value.clamp(DECAY_SCALE_RANGE.0, DECAY_SCALE_RANGE.1);
            }
            SHIMMER => {
                let shimmer = value.clamp(SHIMMER_RANGE.0, SHIMMER_RANGE.1) as f32;
                if shimmer > 0.0 && self.shimmer <= 0.0 {
                    self.clear_shimmer();
                }
                self.shimmer = shimmer;
            }
            SHIMMER_PITCH => {
                self.shimmer_pitch =
                    (value.round().max(0.0) as usize).min(SHIMMER_PITCH_SEMITONES.len() - 1);
            }
            MODE => {
                let mode = (value.round().max(0.0) as usize).min(MODE_LABELS.len() - 1);
                if mode != self.mode {
                    // The engine coming in starts silent.
                    self.cloud.clear();
                    for channel in &mut self.channels {
                        channel.combs.iter_mut().for_each(Comb::clear);
                    }
                    self.mode = mode;
                }
            }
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
        if transport.tempo != self.tempo {
            self.tempo = transport.tempo;
            self.update();
        }
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let comb_count = COMB_LENGTHS.len() as f32;
        let norm = 1.0 / comb_count.sqrt();
        let near = self.width / 2.0 + 0.5;
        let far = (1.0 - self.width) / 2.0;
        // Frozen, the loops neither lose level nor change tone.
        let shared = if self.freeze {
            Loop {
                damping: 0.0,
                low_damping: 0.0,
                low_coef: self.low_coef,
            }
        } else {
            Loop {
                damping: self.damping,
                low_damping: self.low_damping,
                low_coef: self.low_coef,
            }
        };
        let mod_step = (self.mod_rate / self.rate) as f32;
        let cloud = self.mode == MODE_CLOUD;
        let moving = self.swing > 0.0 || cloud;
        let shimmering = self.shimmer > 0.0;
        let shimmer_gain = self.shimmer * SHIMMER_MAX_GAIN;
        let cloud_diffusion = CLOUD_ALLPASS_MIN + self.diffusion * CLOUD_DIFFUSION_SCALE;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let lfo = if moving {
                self.lfo.sin_cos()
            } else {
                (0.0, 1.0)
            };
            let mix_now = self.mix.peek(frame);
            let mono = (left + right) * 0.5;
            self.pre.push(mono);
            let fed = self.pre.read(self.predelay + 1);
            let inputs = if shimmering {
                let [left, right] = &self.channels;
                [fed + left.shimmer.back, fed + right.shimmer.back]
            } else {
                [fed; CHANNELS]
            };
            let tails = if cloud {
                self.cloud.process(
                    inputs,
                    CloudFrame {
                        damping: shared.damping,
                        low_damping: shared.low_damping,
                        low_coef: shared.low_coef,
                        diffusion: cloud_diffusion,
                        lfo,
                    },
                )
            } else {
                let mut sums = [0.0_f32; CHANNELS];
                for ((channel, sum), input) in self.channels.iter_mut().zip(&mut sums).zip(inputs) {
                    for (comb, phase) in channel.combs.iter_mut().zip(channel.phases) {
                        let swing = if self.swing > 0.0 {
                            self.swing * 0.5 * (1.0 + phase.sine(lfo))
                        } else {
                            0.0
                        };
                        *sum += comb.process(input, shared, swing);
                    }
                    *sum *= norm;
                }
                sums
            };
            let mut wet = [0.0_f32; CHANNELS];
            for (channel, (wet, tail)) in self.channels.iter_mut().zip(wet.iter_mut().zip(tails)) {
                let mut tail = tail;
                for allpass in &mut channel.allpasses {
                    tail = allpass.process(tail, self.diffusion);
                }
                *wet = tail * self.late;
                if self.early > 0.0 {
                    let early: f32 = channel
                        .taps
                        .iter()
                        .map(|(frames, gain)| self.pre.read(self.predelay + frames + 1) * gain)
                        .sum();
                    *wet += early * self.early;
                }
                if shimmering {
                    let guarded = channel.shimmer.guard.process(tail);
                    channel.shimmer.line.push(guarded);
                }
            }
            if shimmering {
                let taps = self.shimmer_taps.taps();
                for channel in &mut self.channels {
                    let shimmer = &mut channel.shimmer;
                    let shifted = shimmer.tone.process(taps.read(&shimmer.line));
                    shimmer.high = flush_denormal(
                        shimmer.high * self.shimmer_high_coef
                            + shifted * (1.0 - self.shimmer_high_coef),
                    );
                    shimmer.back = (shifted - shimmer.high).tanh() * shimmer_gain;
                }
                self.shimmer_taps.advance(self.shimmer_speed);
            }
            if moving {
                self.lfo.advance(mod_step);
            }
            let (wet_left, wet_right) =
                (wet[0] * near + wet[1] * far, wet[1] * near + wet[0] * far);
            out_left[frame] = left * (1.0 - mix_now) + wet_left * mix_now;
            out_right[frame] = right * (1.0 - mix_now) + wet_right * mix_now;
        }
        self.mix.advance(in_left.len());
    }
}
