//! The delay processor.

use super::config::*;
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
    ]
}

pub(super) struct Delay {
    sample_rate: f64,
    time_ms: f64,
    feedback: f32,
    mix: f32,
    /// Delay in frames, below the line length.
    delay: usize,
    lines: [Vec<f32>; CHANNELS],
    write: usize,
}

impl Delay {
    pub(super) fn new() -> Self {
        Self {
            sample_rate: 0.0,
            time_ms: TIME_DEFAULT,
            feedback: FEEDBACK_DEFAULT as f32,
            mix: MIX_DEFAULT as f32,
            delay: 0,
            lines: [Vec::new(), Vec::new()],
            write: 0,
        }
    }

    fn update(&mut self) {
        let length = self.lines[0].len();
        let frames = (self.time_ms / MS_PER_SECOND * self.sample_rate).round() as usize;
        self.delay = frames.clamp(1, length.saturating_sub(1).max(1));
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
        let start = self.write;
        for ((input, output), line) in inputs.into_iter().zip(outputs).zip(&mut self.lines) {
            // Not prepared yet: pass the signal through.
            if length <= self.delay {
                output.copy_from_slice(input);
                continue;
            }
            let mut write = start;
            for (dry, out) in input.iter().zip(output.iter_mut()) {
                let read = (write + length - self.delay) % length;
                let echo = line[read];
                line[write] = dry + echo * self.feedback;
                *out = dry * (1.0 - self.mix) + echo * self.mix;
                write = (write + 1) % length;
            }
        }
        if length > 0 {
            self.write = (start + inputs[0].len()) % length;
        }
    }
}

impl Processor for Delay {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.sample_rate = f64::from(setup.sample_rate.max(1));
        let length = (MAX_TIME_MS / MS_PER_SECOND * self.sample_rate).ceil() as usize + 1;
        self.lines = [vec![0.0; length], vec![0.0; length]];
        self.write = 0;
        self.update();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(|line| line.fill(0.0));
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        match id.0 {
            TIME => self.time_ms = value.clamp(TIME_RANGE.0, TIME_RANGE.1),
            FEEDBACK => self.feedback = value.clamp(FEEDBACK_RANGE.0, FEEDBACK_RANGE.1) as f32,
            MIX => self.mix = value.clamp(MIX_RANGE.0, MIX_RANGE.1) as f32,
            _ => return,
        }
        self.update();
    }
}
