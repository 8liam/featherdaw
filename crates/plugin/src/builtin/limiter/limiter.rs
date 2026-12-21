//! The limiter processor.
//!
//! The gain needed to keep each sample under the ceiling is the smallest value
//! over a window of one lookahead plus a frame (a monotonic deque), then a
//! release ramp, then a moving average over one lookahead. The audio is
//! delayed by the same lookahead, so the average has already fallen to the
//! needed gain when a peak arrives. A final clamp covers rounding.

use super::config::*;
use crate::builtin::dsp::{
    DelayLine, SmoothedParam, db_to_lin, lin_to_db, ms_to_frames, time_coef,
};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, db_param, metered_effect_factory,
    ms_linear_param, ms_param,
};
use crate::builtin::factory::MeteredFactory;
use crate::config::CHANNELS;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MeteredFactory {
    metered_effect_factory(LIMITER_ID, NAME, params, |meter| {
        Box::new(EffectProcessor::metered(Limiter::new(), meter))
    })
}

fn params() -> Vec<ParamDescriptor> {
    vec![
        db_param(GAIN, GAIN_NAME, GAIN_RANGE, GAIN_DEFAULT),
        db_param(CEILING, CEILING_NAME, CEILING_RANGE, CEILING_DEFAULT),
        ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        ms_linear_param(
            LOOKAHEAD,
            LOOKAHEAD_NAME,
            LOOKAHEAD_RANGE,
            LOOKAHEAD_DEFAULT,
        ),
    ]
}

/// A sliding minimum over the last `window` values, in a fixed ring.
#[derive(Default)]
struct SlidingMin {
    entries: Vec<(u64, f32)>,
    head: usize,
    len: usize,
}

impl SlidingMin {
    fn allocate(&mut self, capacity: usize) {
        self.entries = vec![(0, 1.0); capacity.max(2)];
        self.clear();
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// Pushes the value at time `time` and returns the minimum of the
    /// values from `time - span` to `time`.
    fn push(&mut self, time: u64, value: f32, span: u64) -> f32 {
        let capacity = self.entries.len();
        while self.len > 0 {
            let back = (self.head + self.len - 1) % capacity;
            if self.entries[back].1 >= value {
                self.len -= 1;
            } else {
                break;
            }
        }
        // Expired entries leave from the front, so there is always room.
        while self.len > 0 && time - self.entries[self.head].0 > span {
            self.head = (self.head + 1) % capacity;
            self.len -= 1;
        }
        if self.len == capacity {
            self.head = (self.head + 1) % capacity;
            self.len -= 1;
        }
        let slot = (self.head + self.len) % capacity;
        self.entries[slot] = (time, value);
        self.len += 1;
        self.entries[self.head].1
    }
}

pub(super) struct Limiter {
    rate: f64,
    input: SmoothedParam,
    ceiling: f32,
    release_ms: f64,
    release: f32,
    lookahead_ms: f64,
    /// Lookahead in frames, at least 1.
    lookahead: usize,
    time: u64,
    lines: [DelayLine; CHANNELS],
    history: [[f32; 3]; CHANNELS],
    minimum: SlidingMin,
    released: f32,
    average: Vec<f32>,
    average_at: usize,
    average_sum: f64,
    /// Lowest gain since the meter last read it, linear.
    lowest_gain: f32,
}

impl Limiter {
    pub(super) fn new() -> Self {
        let mut limiter = Self {
            rate: DEFAULT_SAMPLE_RATE,
            input: SmoothedParam::new(db_to_lin(GAIN_DEFAULT as f32)),
            ceiling: db_to_lin(CEILING_DEFAULT as f32),
            release_ms: RELEASE_DEFAULT,
            release: 0.0,
            lookahead_ms: LOOKAHEAD_DEFAULT,
            lookahead: 1,
            time: 0,
            lines: [DelayLine::default(), DelayLine::default()],
            history: [[0.0; 3]; CHANNELS],
            minimum: SlidingMin::default(),
            released: 1.0,
            average: Vec::new(),
            average_at: 0,
            average_sum: 0.0,
            lowest_gain: 1.0,
        };
        limiter.update();
        limiter
    }

    fn update(&mut self) {
        self.release = time_coef(self.release_ms, self.rate);
        let wanted = ms_to_frames(self.lookahead_ms, self.rate).max(1);
        let room = self.average.len().saturating_sub(2);
        let lookahead = if room == 0 { wanted } else { wanted.min(room) };
        if lookahead != self.lookahead {
            self.lookahead = lookahead;
            self.clear_gain();
        }
    }

    fn clear_gain(&mut self) {
        self.minimum.clear();
        self.released = 1.0;
        self.average.fill(1.0);
        self.average_sum = self.lookahead as f64;
    }

    /// Largest magnitude near the newest sample, including the estimated
    /// value between the two samples before it.
    fn peak(history: &[f32; 3], sample: f32) -> f32 {
        let [oldest, middle, newest] = *history;
        let between = MIDPOINT_OUTER * (oldest + sample) + MIDPOINT_INNER * (middle + newest);
        sample.abs().max(between.abs())
    }
}

impl Effect for Limiter {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.input.set_rate(sample_rate);
        self.input.snap();
        self.rate = sample_rate;
        let frames = ms_to_frames(LOOKAHEAD_RANGE.1, sample_rate) + 2;
        self.lines.iter_mut().for_each(|line| line.allocate(frames));
        self.minimum.allocate(frames);
        self.average = vec![1.0; frames];
        self.lookahead = 0;
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.history = [[0.0; 3]; CHANNELS];
        self.clear_gain();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            GAIN => self
                .input
                .set(db_to_lin(value.clamp(GAIN_RANGE.0, GAIN_RANGE.1) as f32)),
            CEILING => {
                self.ceiling = db_to_lin(value.clamp(CEILING_RANGE.0, CEILING_RANGE.1) as f32);
            }
            RELEASE => self.release_ms = value.clamp(RELEASE_RANGE.0, RELEASE_RANGE.1),
            LOOKAHEAD => self.lookahead_ms = value.clamp(LOOKAHEAD_RANGE.0, LOOKAHEAD_RANGE.1),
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
        let ring = self.average.len();
        let span = self.lookahead as u64;
        for (frame, (left, right)) in in_left.iter().zip(in_right).enumerate() {
            let input = self.input.peek(frame);
            let samples = [left * input, right * input];
            let mut loudest = 0.0_f32;
            for (channel, sample) in samples.iter().enumerate() {
                loudest = loudest.max(Self::peak(&self.history[channel], *sample));
                let history = &mut self.history[channel];
                *history = [history[1], history[2], *sample];
                self.lines[channel].push(*sample);
            }
            let needed = if loudest > self.ceiling {
                self.ceiling / loudest
            } else {
                1.0
            };
            let lowest = self.minimum.push(self.time, needed, span);
            self.time += 1;
            self.released = if lowest < self.released {
                lowest
            } else {
                lowest + (self.released - lowest) * self.release
            };
            let oldest = self.average[(self.average_at + ring - self.lookahead) % ring];
            self.average_sum += f64::from(self.released) - f64::from(oldest);
            self.average[self.average_at] = self.released;
            self.average_at = (self.average_at + 1) % ring;
            let gain = (self.average_sum / self.lookahead as f64) as f32;
            self.lowest_gain = self.lowest_gain.min(gain);
            let delayed = [
                self.lines[0].read(self.lookahead + 1),
                self.lines[1].read(self.lookahead + 1),
            ];
            out_left[frame] = (delayed[0] * gain).clamp(-self.ceiling, self.ceiling);
            out_right[frame] = (delayed[1] * gain).clamp(-self.ceiling, self.ceiling);
        }
        self.input.advance(in_left.len());
    }

    fn latency(&self) -> u32 {
        self.lookahead as u32
    }

    fn take_reduction_db(&mut self) -> f32 {
        -lin_to_db(std::mem::replace(&mut self.lowest_gain, 1.0)).min(0.0)
    }
}
