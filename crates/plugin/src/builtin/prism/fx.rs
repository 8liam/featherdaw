//! The built-in effect chain: the distortion, chorus, delay and reverb
//! processors, driven by Prism's own parameters.

use super::config::{DISTORTION_SHAPE_OFFSET, PRISM_ID};
use super::params::*;
use crate::builtin::{chorus, delay, distortion, reverb};
use crate::config::CHANNELS;
use crate::registry::ProcessorFactory;
use crate::{
    ParamId, PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorState, TransportInfo,
};

/// One effect and the Prism parameter that switches it on.
struct Unit {
    processor: Box<dyn Processor>,
    switch: usize,
    on: bool,
}

/// A Prism parameter forwarded to an effect parameter, plus an offset.
#[derive(Clone, Copy)]
struct Route {
    param: usize,
    unit: usize,
    target: ParamId,
    offset: f64,
}

pub(super) struct FxChain {
    units: Vec<Unit>,
    routes: Vec<Route>,
    scratch: [Vec<f32>; CHANNELS],
}

/// Each effect: its factory, switch and the forwarded parameters by name.
type Spec = (
    fn() -> Box<dyn ProcessorFactory>,
    usize,
    &'static [(usize, &'static str, f64)],
);

const SPECS: [Spec; 4] = [
    (
        || Box::new(distortion::factory()),
        DIST_ON,
        &[
            (DIST_SHAPE, "Shape", DISTORTION_SHAPE_OFFSET),
            (DIST_DRIVE, "Drive", 0.0),
            (DIST_MIX, "Mix", 0.0),
        ],
    ),
    (
        || Box::new(chorus::factory()),
        CHORUS_ON,
        &[
            (CHORUS_RATE, "Rate", 0.0),
            (CHORUS_DEPTH, "Depth", 0.0),
            (CHORUS_MIX, "Mix", 0.0),
        ],
    ),
    (
        || Box::new(delay::factory()),
        DELAY_ON,
        &[
            (DELAY_SYNC, "Sync", 0.0),
            (DELAY_TIME, "Time", 0.0),
            (DELAY_FEEDBACK, "Feedback", 0.0),
            (DELAY_MIX, "Mix", 0.0),
            (DELAY_PING_PONG, "Ping-pong", 0.0),
        ],
    ),
    (
        || Box::new(reverb::factory()),
        REVERB_ON,
        &[
            (REVERB_SIZE, "Size", 0.0),
            (REVERB_DECAY, "Decay", 0.0),
            (REVERB_DAMPING, "Damping", 0.0),
            (REVERB_MIX, "Mix", 0.0),
        ],
    ),
];

impl FxChain {
    /// Builds the effects. Allocates; call on the UI thread.
    pub(super) fn new() -> Result<Self, PluginError> {
        let mut units = Vec::with_capacity(SPECS.len());
        let mut routes = Vec::new();
        for (unit, (factory, switch, forwarded)) in SPECS.iter().enumerate() {
            let instance = factory().create(&ProcessorState::default())?;
            let params = instance.controller.params();
            for &(param, name, offset) in forwarded.iter() {
                let target = params
                    .iter()
                    .find(|descriptor| descriptor.name == name)
                    .ok_or_else(|| PluginError::CreateFailed {
                        id: crate::ProcessorId::new(PRISM_ID),
                        reason: format!("effect parameter {name} is missing"),
                    })?
                    .id;
                routes.push(Route {
                    param,
                    unit,
                    target,
                    offset,
                });
            }
            units.push(Unit {
                processor: instance.processor,
                switch: *switch,
                on: false,
            });
        }
        Ok(Self {
            units,
            routes,
            scratch: Default::default(),
        })
    }

    pub(super) fn prepare(&mut self, setup: &ProcessSetup) {
        for unit in &mut self.units {
            unit.processor.prepare(setup);
        }
        self.scratch = std::array::from_fn(|_| vec![0.0; setup.max_block_frames]);
    }

    pub(super) fn reset(&mut self) {
        for unit in &mut self.units {
            unit.processor.reset();
        }
    }

    /// Forwards a Prism parameter. Switching an effect on clears its tail.
    pub(super) fn set(&mut self, param: usize, value: f64) {
        for unit in &mut self.units {
            if unit.switch == param {
                let on = value > 0.0;
                if on && !unit.on {
                    unit.processor.reset();
                }
                unit.on = on;
            }
        }
        for route in &self.routes {
            if route.param == param {
                self.units[route.unit]
                    .processor
                    .set_param(route.target, value + route.offset);
            }
        }
    }

    /// Runs the switched-on effects over `left` and `right` in place.
    pub(super) fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        transport: TransportInfo,
    ) {
        let chunk = self.scratch[0].len();
        if chunk == 0 || !self.units.iter().any(|unit| unit.on) {
            return;
        }
        let [scratch_left, scratch_right] = &mut self.scratch;
        for (left, right) in left.chunks_mut(chunk).zip(right.chunks_mut(chunk)) {
            let frames = left.len();
            for unit in self.units.iter_mut().filter(|unit| unit.on) {
                scratch_left[..frames].copy_from_slice(left);
                scratch_right[..frames].copy_from_slice(right);
                let mut block = ProcessBlock {
                    frames,
                    inputs: [&scratch_left[..frames], &scratch_right[..frames]],
                    outputs: [&mut *left, &mut *right],
                    sidechain: None,
                    events: &[],
                    transport,
                };
                unit.processor.process(&mut block);
            }
        }
    }
}
