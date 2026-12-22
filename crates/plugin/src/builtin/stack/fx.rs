//! The effect rack: the built-in chorus, phaser, delay, reverb and equaliser,
//! run in that order after the voices. Stack parameters forward to theirs.

use super::super::factory::{BuiltinFactory, apply_params};
use super::super::{chorus, delay, eq, phaser, reverb};
use super::params::*;
use crate::config::CHANNELS;
use crate::layout::{CurvePoints, ValueOf};
use crate::param::ParamId;
use crate::processor::{ProcessBlock, ProcessSetup, Processor, TransportInfo};
use crate::state::ProcessorState;

/// One unit of the rack: how to build it, its on switch and how Stack
/// parameters map to the effect's own, by the effect's parameter name.
pub(super) struct UnitSpec {
    build: fn() -> BuiltinFactory,
    on: usize,
    params: &'static [(usize, &'static str)],
}

/// The rack, in processing order.
pub(super) const UNITS: [UnitSpec; 5] = [
    UnitSpec {
        build: chorus::factory,
        on: CHORUS,
        params: &[
            (CHORUS + 1, "Rate"),
            (CHORUS + 2, "Depth"),
            (CHORUS + 3, "Mix"),
        ],
    },
    UnitSpec {
        build: phaser::factory,
        on: PHASER,
        params: &[
            (PHASER + 1, "Rate"),
            (PHASER + 2, "Depth"),
            (PHASER + 3, "Feedback"),
            (PHASER + 4, "Mix"),
        ],
    },
    UnitSpec {
        build: delay::factory,
        on: DELAY,
        params: &[
            (DELAY + 1, "Sync"),
            (DELAY + 2, "Time"),
            (DELAY + 3, "Feedback"),
            (DELAY + 4, "Ping-pong"),
            (DELAY + 5, "Mix"),
        ],
    },
    UnitSpec {
        build: reverb::factory,
        on: REVERB,
        params: &[
            (REVERB + 1, "Size"),
            (REVERB + 2, "Decay"),
            (REVERB + 3, "Damping"),
            (REVERB + 4, "Mix"),
        ],
    },
    UnitSpec {
        build: eq::rack_factory,
        on: EQ,
        params: &[
            (EQ + 1, "Low shelf gain"),
            (EQ + 2, "Peak 2 gain"),
            (EQ + 3, "Peak 2 freq"),
            (EQ + 4, "High shelf gain"),
        ],
    },
];

/// The response of the rack's equaliser at Stack's settings.
pub(super) fn eq_picture(value: ValueOf<'_>) -> CurvePoints {
    let descriptors = (eq::rack_factory().params)();
    let routed: Vec<(ParamId, f64)> = UNITS
        .iter()
        .filter(|unit| unit.on == EQ)
        .flat_map(|unit| unit.params)
        .filter_map(|&(param, name)| {
            let descriptor = descriptors.iter().find(|d| d.name == name)?;
            Some((descriptor.id, value(ParamId(param as u32))))
        })
        .collect();
    eq::response_curve(&|id| {
        routed
            .iter()
            .find(|(routed, _)| *routed == id)
            .map(|(_, value)| *value)
            .or_else(|| descriptors.iter().find(|d| d.id == id).map(|d| d.default))
            .unwrap_or(0.0)
    })
}

/// Where a Stack parameter goes.
#[derive(Clone, Copy)]
enum Route {
    None,
    Switch(usize),
    Param(usize, ParamId),
}

struct Unit {
    processor: Box<dyn Processor>,
    on: bool,
}

pub(super) struct Rack {
    units: Vec<Unit>,
    routes: [Route; COUNT],
    scratch: [Vec<f32>; CHANNELS],
}

impl Rack {
    /// Builds every effect at its defaults. Allocates, so call it off the audio thread.
    pub(super) fn new() -> Self {
        let mut routes = [Route::None; COUNT];
        let units = UNITS
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                let factory = (spec.build)();
                let descriptors = (factory.params)();
                let mut processor = (factory.build)();
                apply_params(processor.as_mut(), &descriptors, &ProcessorState::default());
                routes[spec.on] = Route::Switch(index);
                for &(param, name) in spec.params {
                    if let Some(descriptor) = descriptors.iter().find(|d| d.name == name) {
                        routes[param] = Route::Param(index, descriptor.id);
                    }
                }
                Unit {
                    processor,
                    on: false,
                }
            })
            .collect();
        Self {
            units,
            routes,
            scratch: [Vec::new(), Vec::new()],
        }
    }

    /// Whether every Stack effect parameter reaches its effect.
    #[cfg(test)]
    pub(super) fn fully_routed(&self) -> bool {
        UNITS.iter().all(|spec| {
            spec.params
                .iter()
                .all(|&(param, _)| matches!(self.routes[param], Route::Param(..)))
        })
    }

    pub(super) fn prepare(&mut self, setup: &ProcessSetup) {
        for unit in &mut self.units {
            unit.processor.prepare(setup);
        }
        for buffer in &mut self.scratch {
            *buffer = vec![0.0; setup.max_block_frames.max(1)];
        }
    }

    pub(super) fn reset(&mut self) {
        for unit in &mut self.units {
            unit.processor.reset();
        }
    }

    pub(super) fn set_param(&mut self, index: usize, value: f64) {
        match self.routes.get(index).copied().unwrap_or(Route::None) {
            Route::None => {}
            Route::Switch(unit) => {
                if let Some(unit) = self.units.get_mut(unit) {
                    let on = value >= 0.5;
                    if on && !unit.on {
                        unit.processor.reset();
                    }
                    unit.on = on;
                }
            }
            Route::Param(unit, id) => {
                if let Some(unit) = self.units.get_mut(unit) {
                    unit.processor.set_param(id, value);
                }
            }
        }
    }

    /// Runs the enabled effects over `outputs` in place.
    pub(super) fn process(
        &mut self,
        outputs: &mut [&mut [f32]; CHANNELS],
        transport: TransportInfo,
    ) {
        let chunk = self.scratch[0].len();
        if chunk == 0 {
            return;
        }
        let frames = outputs[0].len();
        let [scratch_left, scratch_right] = &mut self.scratch;
        let [left, right] = outputs;
        for unit in self.units.iter_mut().filter(|unit| unit.on) {
            let mut start = 0;
            while start < frames {
                let end = (start + chunk).min(frames);
                let count = end - start;
                scratch_left[..count].copy_from_slice(&left[start..end]);
                scratch_right[..count].copy_from_slice(&right[start..end]);
                let mut block = ProcessBlock {
                    frames: count,
                    inputs: [&scratch_left[..count], &scratch_right[..count]],
                    outputs: [&mut left[start..end], &mut right[start..end]],
                    events: &[],
                    transport,
                    sidechain: None,
                };
                unit.processor.process(&mut block);
                start = end;
            }
        }
    }
}
