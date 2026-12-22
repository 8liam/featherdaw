//! The delay processor.

use std::sync::Arc;

use super::config::*;
use crate::builtin::dsp::{
    Biquad, Coeffs, DelayLine, Follower, Lfo, SmoothedParam, db_to_lin, flush_denormal,
    ms_to_frames, one_pole_coef, saturate,
};
use crate::builtin::effect::metered_effect_factory;
use crate::builtin::effect::{
    db_param, hz_param, is_on, ms_linear_param, percent_param, toggle_param,
};
use crate::builtin::factory::{BuiltinFactory, MeteredFactory};
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};
use crate::processor::{EventKind, ProcessBlock, ProcessSetup, Processor};
use crate::registry::{ProcessorInfo, ProcessorKind};
use crate::state::ProcessorId;
use crate::visual::{MeterBlock, MeterTap};

/// Registry entry of the delay.
pub(in crate::builtin) fn factory() -> BuiltinFactory {
    BuiltinFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(DELAY_ID),
            name: NAME.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
        params,
        build: || Box::new(Delay::new()),
    }
}

/// Registry entry of the editor's instance, with live meters.
pub(in crate::builtin) fn metered_factory() -> MeteredFactory {
    metered_effect_factory(DELAY_ID, NAME, params, |meter| {
        Box::new(Delay {
            meter: Some(meter),
            ..Delay::new()
        })
    })
}

fn params() -> Vec<ParamDescriptor> {
    use ParamDescriptor as P;
    vec![
        P::continuous(
            TIME,
            TIME_NAME,
            TIME_RANGE,
            TIME_DEFAULT,
            ParamUnit::Milliseconds,
            ParamCurve::Logarithmic,
        ),
        P::continuous(
            FEEDBACK,
            FEEDBACK_NAME,
            FEEDBACK_RANGE,
            FEEDBACK_DEFAULT,
            ParamUnit::Percent,
            ParamCurve::Linear,
        ),
        P::continuous(
            MIX,
            MIX_NAME,
            MIX_RANGE,
            MIX_DEFAULT,
            ParamUnit::Percent,
            ParamCurve::Linear,
        ),
        P::choice(SYNC, SYNC_NAME, &SYNC_LABELS, SYNC_DEFAULT),
        toggle_param(PING_PONG, PING_PONG_NAME, false),
        hz_param(
            FEEDBACK_LOW_PASS,
            FEEDBACK_LOW_PASS_NAME,
            FEEDBACK_LOW_PASS_RANGE,
            FEEDBACK_LOW_PASS_DEFAULT,
        ),
        hz_param(
            FEEDBACK_HIGH_PASS,
            FEEDBACK_HIGH_PASS_NAME,
            FEEDBACK_HIGH_PASS_RANGE,
            FEEDBACK_HIGH_PASS_DEFAULT,
        ),
        percent_param(SPREAD, SPREAD_NAME, SPREAD_RANGE, SPREAD_DEFAULT),
        percent_param(
            FEEDBACK_RESONANCE,
            FEEDBACK_RESONANCE_NAME,
            FEEDBACK_RESONANCE_RANGE,
            FEEDBACK_RESONANCE_DEFAULT,
        ),
        hz_param(MOD_RATE, MOD_RATE_NAME, MOD_RATE_RANGE, MOD_RATE_DEFAULT),
        ms_linear_param(
            MOD_DEPTH,
            MOD_DEPTH_NAME,
            MOD_DEPTH_RANGE,
            MOD_DEPTH_DEFAULT,
        ),
        percent_param(
            DIFFUSION,
            DIFFUSION_NAME,
            DIFFUSION_RANGE,
            DIFFUSION_DEFAULT,
        ),
        db_param(DRIVE, DRIVE_NAME, DRIVE_RANGE, DRIVE_DEFAULT),
        percent_param(DUCKING, DUCKING_NAME, DUCKING_RANGE, DUCKING_DEFAULT),
        percent_param(SMEAR, SMEAR_NAME, SMEAR_RANGE, SMEAR_DEFAULT),
    ]
}

/// Filters on the feedback path of one channel: one-poles while the
/// resonance is zero, resonant biquads above it.
#[derive(Clone, Copy)]
struct FeedbackFilter {
    low: f32,
    high: f32,
    low_biquad: Biquad,
    high_biquad: Biquad,
}

impl Default for FeedbackFilter {
    fn default() -> Self {
        Self {
            low: 0.0,
            high: 0.0,
            low_biquad: Biquad::new(),
            high_biquad: Biquad::new(),
        }
    }
}

/// Schroeder all-passes in series that smear each echo.
#[derive(Clone)]
struct Diffuser<const N: usize> {
    lines: [DelayLine; N],
    lengths: [usize; N],
}

impl<const N: usize> Default for Diffuser<N> {
    fn default() -> Self {
        Self {
            lines: std::array::from_fn(|_| DelayLine::default()),
            lengths: [0; N],
        }
    }
}

impl<const N: usize> Diffuser<N> {
    /// Sizes the stages to `ms` each. Allocates.
    fn allocate(&mut self, ms: [f64; N], sample_rate: f64) {
        for ((line, length), ms) in self.lines.iter_mut().zip(&mut self.lengths).zip(ms) {
            *length = ms_to_frames(ms, sample_rate).max(1);
            line.allocate(*length + 1);
        }
    }

    fn clear(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
    }

    #[inline]
    fn process(&mut self, input: f32, gain: f32) -> f32 {
        let mut signal = input;
        for (line, length) in self.lines.iter_mut().zip(self.lengths) {
            let delayed = line.read(length);
            let stored = flush_denormal(signal + delayed * gain);
            line.push(stored);
            signal = delayed - stored * gain;
        }
        signal
    }
}

pub(super) struct Delay {
    sample_rate: f64,
    time_ms: f64,
    feedback: f32,
    mix: SmoothedParam,
    /// Index into `SYNC_BEATS`.
    sync: usize,
    ping_pong: bool,
    /// Tempo of the current block, 0 when the host gives none.
    tempo: f64,
    low_pass_hz: f64,
    high_pass_hz: f64,
    low_pass_on: bool,
    high_pass_on: bool,
    low_pass_coef: f32,
    high_pass_coef: f32,
    filters: [FeedbackFilter; CHANNELS],
    /// Delay in frames per channel, below the line length.
    delay: usize,
    delay_right: usize,
    spread: f64,
    resonance: f64,
    resonant: bool,
    mod_rate: f64,
    mod_depth_ms: f64,
    /// Modulation swing in frames, zero when off.
    mod_depth: f32,
    lfo: Lfo,
    diffusion: f32,
    diffusers: [Diffuser<2>; CHANNELS],
    smear: f32,
    smearers: [Diffuser<4>; CHANNELS],
    drive_db: f32,
    drive: f32,
    ducking: f32,
    duck: Follower,
    lines: [Vec<f32>; CHANNELS],
    write: usize,
    /// Where the editor's meters read the levels, when it has any.
    meter: Option<Arc<MeterTap>>,
}

impl Delay {
    pub(super) fn new() -> Self {
        let mut delay = Self {
            sample_rate: 0.0,
            time_ms: TIME_DEFAULT,
            feedback: FEEDBACK_DEFAULT as f32,
            mix: SmoothedParam::new(MIX_DEFAULT as f32),
            sync: SYNC_DEFAULT,
            ping_pong: false,
            tempo: 0.0,
            low_pass_hz: FEEDBACK_LOW_PASS_DEFAULT,
            high_pass_hz: FEEDBACK_HIGH_PASS_DEFAULT,
            low_pass_on: false,
            high_pass_on: false,
            low_pass_coef: 0.0,
            high_pass_coef: 0.0,
            filters: [FeedbackFilter::default(); CHANNELS],
            delay: 0,
            delay_right: 0,
            spread: SPREAD_DEFAULT,
            resonance: FEEDBACK_RESONANCE_DEFAULT,
            resonant: false,
            mod_rate: MOD_RATE_DEFAULT,
            mod_depth_ms: MOD_DEPTH_DEFAULT,
            mod_depth: 0.0,
            lfo: Lfo::default(),
            diffusion: DIFFUSION_DEFAULT as f32,
            diffusers: [Diffuser::default(), Diffuser::default()],
            smear: SMEAR_DEFAULT as f32,
            smearers: [Diffuser::default(), Diffuser::default()],
            drive_db: DRIVE_DEFAULT as f32,
            drive: 1.0,
            ducking: DUCKING_DEFAULT as f32,
            duck: Follower::default(),
            lines: [Vec::new(), Vec::new()],
            write: 0,
            meter: None,
        };
        delay.update();
        delay
    }

    /// Delay time in milliseconds: the synced length when the host has a
    /// tempo, else the free time.
    fn time(&self) -> f64 {
        let beats = SYNC_BEATS[self.sync];
        if beats > 0.0 && self.tempo > 0.0 {
            beats * SECONDS_PER_MINUTE / self.tempo * MS_PER_SECOND
        } else {
            self.time_ms
        }
    }

    fn update(&mut self) {
        let length = self.lines[0].len();
        let longest = length.saturating_sub(1).max(1);
        let time = self.time();
        let frames = (time / MS_PER_SECOND * self.sample_rate).round() as usize;
        self.delay = frames.clamp(1, longest);
        let right = (time * (1.0 + self.spread) / MS_PER_SECOND * self.sample_rate).round();
        self.delay_right = (right as usize).clamp(1, longest);
        let rate = self.sample_rate.max(1.0);
        // Keep room for the modulation swing and the interpolation frame.
        let room = longest.saturating_sub(self.delay.max(self.delay_right) + 1) as f32;
        self.mod_depth = ((self.mod_depth_ms / MS_PER_SECOND * rate) as f32).min(room);
        self.drive = db_to_lin(self.drive_db);
        self.resonant = self.resonance > 0.0;
        // Unprepared (no rate yet) or one-pole mode: no biquads to set.
        if self.resonant && self.sample_rate > 0.0 {
            let q = RESONANCE_Q_MIN + (RESONANCE_Q_MAX - RESONANCE_Q_MIN) * self.resonance;
            let low = Coeffs::low_pass(self.low_pass_hz, q, rate);
            let high = Coeffs::high_pass(self.high_pass_hz, q, rate);
            for filter in &mut self.filters {
                filter.low_biquad.set(low);
                filter.high_biquad.set(high);
            }
        }
        self.low_pass_on = self.low_pass_hz < FEEDBACK_LOW_PASS_DEFAULT;
        self.high_pass_on = self.high_pass_hz > FEEDBACK_HIGH_PASS_DEFAULT;
        self.low_pass_coef = one_pole_coef(self.low_pass_hz, rate);
        self.high_pass_coef = one_pole_coef(self.high_pass_hz, rate);
    }

    /// Runs one echo sample through the feedback filters.
    #[inline]
    fn filter(&mut self, channel: usize, echo: f32) -> f32 {
        let state = &mut self.filters[channel];
        let mut signal = echo;
        if self.resonant {
            if self.low_pass_on {
                signal = state.low_biquad.process(signal);
            }
            if self.high_pass_on {
                signal = state.high_biquad.process(signal);
            }
            return signal;
        }
        if self.low_pass_on {
            state.low = flush_denormal(
                state.low * self.low_pass_coef + signal * (1.0 - self.low_pass_coef),
            );
            signal = state.low;
        }
        if self.high_pass_on {
            state.high = flush_denormal(
                state.high * self.high_pass_coef + signal * (1.0 - self.high_pass_coef),
            );
            signal -= state.high;
        }
        signal
    }

    /// Diffusion, smear and drive on the feedback path, each skipped when
    /// off. Smear also soft-clips, so a dense loop cannot build up.
    #[inline]
    fn color(&mut self, channel: usize, signal: f32) -> f32 {
        let mut signal = signal;
        if self.diffusion > 0.0 {
            signal = self.diffusers[channel].process(signal, self.diffusion * DIFFUSION_MAX_GAIN);
        }
        if self.smear > 0.0 {
            signal = self.smearers[channel]
                .process(signal, self.smear * SMEAR_MAX_GAIN)
                .tanh();
        }
        if self.drive_db > 0.0 {
            signal = saturate(signal, self.drive, self.drive_db / DRIVE_FADE_DB);
        }
        signal
    }

    /// The line of `channel` read `delay` frames back, with linear
    /// interpolation.
    #[inline]
    fn read_frac(&self, channel: usize, write: usize, delay: f32) -> f32 {
        let line = &self.lines[channel];
        let length = line.len();
        let whole = delay as usize;
        let frac = delay - whole as f32;
        let near = line[(write + length - whole) % length];
        let far = line[(write + length - whole - 1) % length];
        near + (far - near) * frac
    }
}

impl Segmented for Delay {
    fn event(&mut self, kind: &EventKind) {
        if let EventKind::Param { id, value } = *kind {
            self.set_param(id, value);
        }
    }

    fn render(&mut self, inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]) {
        let length = self.lines[0].len();
        // Not prepared yet: pass the signal through.
        if length <= self.delay {
            for (input, output) in inputs.into_iter().zip(outputs) {
                output.copy_from_slice(input);
            }
            return;
        }
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = outputs;
        let mut write = self.write;
        let mod_step = (self.mod_rate / self.sample_rate) as f32;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let mix_now = self.mix.peek(frame);
            let echo = if self.mod_depth > 0.0 {
                let swing = |offset: f32| self.mod_depth * 0.5 * (1.0 + self.lfo.sine(offset));
                let left_delay = self.delay as f32 + swing(0.0);
                let right_delay = self.delay_right as f32 + swing(MOD_STEREO_PHASE);
                self.lfo.advance(mod_step);
                [
                    self.read_frac(0, write, left_delay),
                    self.read_frac(1, write, right_delay),
                ]
            } else {
                let read = (write + length - self.delay) % length;
                let read_right = (write + length - self.delay_right) % length;
                [self.lines[0][read], self.lines[1][read_right]]
            };
            let filtered = [self.filter(0, echo[0]), self.filter(1, echo[1])];
            let fed = [self.color(0, filtered[0]), self.color(1, filtered[1])];
            let wet = if self.ducking > 0.0 {
                let level = self.duck.follow(left.abs().max(right.abs()));
                1.0 - self.ducking * (level / DUCK_FULL_LEVEL).min(1.0)
            } else {
                1.0
            };
            let (next_left, next_right) = if self.ping_pong {
                // The input enters on the left; each side feeds the other.
                (
                    (left + right) * 0.5 + fed[1] * self.feedback,
                    fed[0] * self.feedback,
                )
            } else {
                (
                    left + fed[0] * self.feedback,
                    right + fed[1] * self.feedback,
                )
            };
            self.lines[0][write] = next_left;
            self.lines[1][write] = next_right;
            out_left[frame] = left * (1.0 - mix_now) + echo[0] * wet * mix_now;
            out_right[frame] = right * (1.0 - mix_now) + echo[1] * wet * mix_now;
            write = (write + 1) % length;
        }
        self.write = write;
        self.mix.advance(in_left.len());
        if let Some(meter) = &self.meter {
            meter.record(MeterBlock {
                input: inputs,
                output: [&*out_left, &*out_right],
                reduction_db: 0.0,
            });
        }
    }
}

impl Processor for Delay {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.sample_rate = f64::from(setup.sample_rate.max(1));
        if let Some(meter) = &self.meter {
            meter.set_sample_rate(self.sample_rate);
        }
        self.mix.set_rate(self.sample_rate);
        self.mix.snap();
        let length = (BUFFER_MS / MS_PER_SECOND * self.sample_rate).ceil() as usize + 1;
        self.lines = [vec![0.0; length], vec![0.0; length]];
        self.write = 0;
        self.filters = [FeedbackFilter::default(); CHANNELS];
        for (diffuser, ms) in self.diffusers.iter_mut().zip(DIFFUSER_MS) {
            diffuser.allocate(ms, self.sample_rate);
        }
        for (smearer, ms) in self.smearers.iter_mut().zip(SMEAR_MS) {
            smearer.allocate(ms, self.sample_rate);
        }
        self.duck
            .set(DUCK_ATTACK_MS, DUCK_RELEASE_MS, self.sample_rate);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|line| line.fill(0.0));
        self.filters = [FeedbackFilter::default(); CHANNELS];
        self.update();
        self.diffusers.iter_mut().for_each(Diffuser::clear);
        self.smearers.iter_mut().for_each(Diffuser::clear);
        self.duck.reset();
        self.lfo.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        if block.transport.tempo != self.tempo {
            self.tempo = block.transport.tempo;
            self.update();
        }
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        // NaN passes every clamp below and would poison the delay line.
        if value.is_nan() {
            return;
        }
        match id.0 {
            TIME => self.time_ms = value.clamp(TIME_RANGE.0, TIME_RANGE.1),
            FEEDBACK => self.feedback = value.clamp(FEEDBACK_RANGE.0, FEEDBACK_RANGE.1) as f32,
            MIX => self.mix.set(value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32),
            SYNC => self.sync = value.round().clamp(0.0, (SYNC_BEATS.len() - 1) as f64) as usize,
            PING_PONG => self.ping_pong = is_on(value),
            FEEDBACK_LOW_PASS => {
                self.low_pass_hz =
                    value.clamp(FEEDBACK_LOW_PASS_RANGE.0, FEEDBACK_LOW_PASS_RANGE.1);
            }
            FEEDBACK_HIGH_PASS => {
                self.high_pass_hz =
                    value.clamp(FEEDBACK_HIGH_PASS_RANGE.0, FEEDBACK_HIGH_PASS_RANGE.1);
            }
            SPREAD => self.spread = value.clamp(SPREAD_RANGE.0, SPREAD_RANGE.1),
            FEEDBACK_RESONANCE => {
                self.resonance =
                    value.clamp(FEEDBACK_RESONANCE_RANGE.0, FEEDBACK_RESONANCE_RANGE.1);
            }
            MOD_RATE => self.mod_rate = value.clamp(MOD_RATE_RANGE.0, MOD_RATE_RANGE.1),
            MOD_DEPTH => self.mod_depth_ms = value.clamp(MOD_DEPTH_RANGE.0, MOD_DEPTH_RANGE.1),
            DIFFUSION => {
                self.diffusion = value.clamp(DIFFUSION_RANGE.0, DIFFUSION_RANGE.1) as f32;
            }
            DRIVE => self.drive_db = value.clamp(DRIVE_RANGE.0, DRIVE_RANGE.1) as f32,
            DUCKING => self.ducking = value.clamp(DUCKING_RANGE.0, DUCKING_RANGE.1) as f32,
            SMEAR => {
                let smear = value.clamp(SMEAR_RANGE.0, SMEAR_RANGE.1) as f32;
                if smear > 0.0 && self.smear <= 0.0 {
                    self.smearers.iter_mut().for_each(Diffuser::clear);
                }
                self.smear = smear;
            }
            _ => return,
        }
        self.update();
    }

    fn latency(&self) -> u32 {
        0
    }
}
