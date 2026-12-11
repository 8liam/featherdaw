//! Global effects: the built-in chorus, delay and reverb in series, each
//! skipped while its mix is zero.

use super::config::*;
use crate::builtin::{chorus, delay, reverb};
use crate::config::CHANNELS;
use crate::{
    ParamId, PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorFactory, ProcessorState,
};

struct Stage {
    processor: Box<dyn Processor>,
    /// Atlas parameter id and the effect's id for each forwarded control.
    controls: [(usize, u32); 3],
    mix: f64,
}

pub(super) struct Fx {
    stages: [Stage; 3],
    scratch: [Vec<f32>; CHANNELS],
}

fn stage(
    factory: &dyn ProcessorFactory,
    controls: [(usize, u32); 3],
) -> Result<Stage, PluginError> {
    Ok(Stage {
        processor: factory.create(&ProcessorState::default())?.processor,
        controls,
        mix: 0.0,
    })
}

impl Fx {
    pub(super) fn new() -> Result<Self, PluginError> {
        use chorus::ids as c;
        use delay::ids as d;
        use reverb::ids as r;
        Ok(Self {
            stages: [
                stage(
                    &chorus::factory(),
                    [
                        (CHORUS_MIX, c::MIX),
                        (CHORUS_RATE, c::RATE),
                        (CHORUS_DEPTH, c::DEPTH),
                    ],
                )?,
                stage(
                    &delay::factory(),
                    [
                        (DELAY_MIX, d::MIX),
                        (DELAY_TIME, d::TIME),
                        (DELAY_FEEDBACK, d::FEEDBACK),
                    ],
                )?,
                stage(
                    &reverb::factory(),
                    [
                        (REVERB_MIX, r::MIX),
                        (REVERB_SIZE, r::SIZE),
                        (REVERB_DECAY, r::DECAY),
                    ],
                )?,
            ],
            scratch: Default::default(),
        })
    }

    /// Forwards Atlas parameter `index` to the effect it controls.
    pub(super) fn set(&mut self, index: usize, value: f64) {
        for stage in &mut self.stages {
            for (control, (atlas, effect)) in stage.controls.iter().enumerate() {
                if *atlas == index {
                    stage.processor.set_param(ParamId(*effect), value);
                    if control == 0 {
                        stage.mix = value;
                    }
                }
            }
        }
    }

    pub(super) fn prepare(&mut self, setup: &ProcessSetup) {
        for stage in &mut self.stages {
            stage.processor.prepare(setup);
        }
        for buffer in &mut self.scratch {
            *buffer = vec![0.0; setup.max_block_frames.max(1)];
        }
    }

    pub(super) fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.processor.reset();
        }
    }

    /// Runs the effects over the block's outputs in place, in chunks of the
    /// prepared block size. Does nothing before `prepare`.
    pub(super) fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let chunk = self.scratch[0].len();
        if chunk == 0 {
            return;
        }
        let [left, right] = &mut block.outputs;
        let mut start = 0;
        while start < block.frames {
            let end = (start + chunk).min(block.frames);
            let frames = end - start;
            for stage in &mut self.stages {
                if stage.mix <= 0.0 {
                    continue;
                }
                let [scratch_left, scratch_right] = &mut self.scratch;
                scratch_left[..frames].copy_from_slice(&left[start..end]);
                scratch_right[..frames].copy_from_slice(&right[start..end]);
                let mut inner = ProcessBlock {
                    frames,
                    inputs: [&scratch_left[..frames], &scratch_right[..frames]],
                    outputs: [&mut left[start..end], &mut right[start..end]],
                    events: &[],
                    transport: block.transport,
                    sidechain: None,
                };
                stage.processor.process(&mut inner);
            }
            start = end;
        }
    }
}
