//! The delay processor.

use super::config::*;
use crate::builtin::dsp::{SmoothedParam, flush_denormal, one_pole_coef};
use crate::builtin::effect::{hz_param, is_on, toggle_param};
use crate::builtin::factory::BuiltinFactory;
use crate::builtin::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};
use crate::processor::{EventKind, ProcessBlock, ProcessSetup, Processor};
use crate::registry::{ProcessorInfo, ProcessorKind};
use crate::state::ProcessorId;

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
    ]
}

/// One-pole filters on the feedback path of one channel.
#[derive(Clone, Copy, Default)]
struct FeedbackFilter {
    low: f32,
    high: f32,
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
    /// Delay in frames, below the line length.
    delay: usize,
    lines: [Vec<f32>; CHANNELS],
    write: usize,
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
            lines: [Vec::new(), Vec::new()],
            write: 0,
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
        let frames = (self.time() / MS_PER_SECOND * self.sample_rate).round() as usize;
        self.delay = frames.clamp(1, length.saturating_sub(1).max(1));
        let rate = self.sample_rate.max(1.0);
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
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let mix_now = self.mix.peek(frame);
            let read = (write + length - self.delay) % length;
            let echo = [self.lines[0][read], self.lines[1][read]];
            let fed = [self.filter(0, echo[0]), self.filter(1, echo[1])];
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
            out_left[frame] = left * (1.0 - mix_now) + echo[0] * mix_now;
            out_right[frame] = right * (1.0 - mix_now) + echo[1] * mix_now;
            write = (write + 1) % length;
        }
        self.write = write;
        self.mix.advance(in_left.len());
    }
}

impl Processor for Delay {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.sample_rate = f64::from(setup.sample_rate.max(1));
        self.mix.set_rate(self.sample_rate);
        self.mix.snap();
        let length = (BUFFER_MS / MS_PER_SECOND * self.sample_rate).ceil() as usize + 1;
        self.lines = [vec![0.0; length], vec![0.0; length]];
        self.write = 0;
        self.filters = [FeedbackFilter::default(); CHANNELS];
        self.update();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|line| line.fill(0.0));
        self.filters = [FeedbackFilter::default(); CHANNELS];
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        if block.transport.tempo != self.tempo {
            self.tempo = block.transport.tempo;
            self.update();
        }
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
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
            _ => return,
        }
        self.update();
    }

    fn latency(&self) -> u32 {
        0
    }
}
