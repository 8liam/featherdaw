//! The effect rack: Hyper, distortion (the built-in shapes or Prism's own
//! modes), flanger, phaser, chorus, delay, compressor, reverb, EQ and a
//! filter, in that order, driven by Prism's own parameters.

use super::config::*;
use super::hyper::{HYPER_PARAMS, Hyper, SHAPER_PARAMS, Shaper};
use super::params::SPECS as PARAMS;
use super::params::*;
use crate::builtin::{chorus, compressor, delay, distortion, eq, filter, flanger, phaser, reverb};
use crate::config::CHANNELS;
use crate::registry::ProcessorFactory;
use crate::{
    ParamId, PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorState, TransportInfo,
};

/// When a unit runs, besides its switch.
#[derive(Clone, Copy, PartialEq)]
enum Gate {
    Always,
    /// Only while Distortion Mode picks the built-in shapes.
    ShapeMode,
    /// Only while Distortion Mode picks one of Prism's own shapers.
    OwnMode,
}

/// Where a unit's processor comes from.
#[derive(Clone, Copy)]
enum Source {
    Builtin(fn() -> Box<dyn ProcessorFactory>),
    /// A Prism processor and its parameter names, in id order.
    Native(fn() -> Box<dyn Processor>, &'static [&'static str]),
}

/// One effect and the Prism parameter that switches it on.
struct Unit {
    processor: Box<dyn Processor>,
    switch: usize,
    gate: Gate,
    switched: bool,
    mode_ok: bool,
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
    /// The value last sent for each modulated effect parameter.
    applied: [f64; FX_DESTS],
}

/// Each effect: its source, switch, gate and the forwarded parameters by name.
type Spec = (Source, usize, Gate, &'static [(usize, &'static str, f64)]);

const UNITS: [Spec; 11] = [
    (
        Source::Native(|| Box::new(Hyper::default()), &HYPER_PARAMS),
        HYPER_ON,
        Gate::Always,
        &[
            (HYPER_RATE, "Rate", 0.0),
            (HYPER_DETUNE, "Detune", 0.0),
            (HYPER_UNISON, "Unison", 0.0),
            (HYPER_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(distortion::factory())),
        DIST_ON,
        Gate::ShapeMode,
        &[
            (DIST_SHAPE, "Shape", DISTORTION_SHAPE_OFFSET),
            (DIST_DRIVE, "Drive", 0.0),
            (DIST_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Native(|| Box::new(Shaper::default()), &SHAPER_PARAMS),
        DIST_ON,
        Gate::OwnMode,
        &[
            (DIST_MODE, "Mode", 0.0),
            (DIST_DRIVE, "Drive", 0.0),
            (DIST_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(flanger::factory())),
        FLANGER_ON,
        Gate::Always,
        &[
            (FLANGER_RATE, "Rate", 0.0),
            (FLANGER_DEPTH, "Depth", 0.0),
            (FLANGER_FEEDBACK, "Feedback", 0.0),
            (FLANGER_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(phaser::factory())),
        PHASER_ON,
        Gate::Always,
        &[
            (PHASER_RATE, "Rate", 0.0),
            (PHASER_DEPTH, "Depth", 0.0),
            (PHASER_FEEDBACK, "Feedback", 0.0),
            (PHASER_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(chorus::factory())),
        CHORUS_ON,
        Gate::Always,
        &[
            (CHORUS_RATE, "Rate", 0.0),
            (CHORUS_DEPTH, "Depth", 0.0),
            (CHORUS_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(delay::factory())),
        DELAY_ON,
        Gate::Always,
        &[
            (DELAY_SYNC, "Sync", 0.0),
            (DELAY_TIME, "Time", 0.0),
            (DELAY_FEEDBACK, "Feedback", 0.0),
            (DELAY_MIX, "Mix", 0.0),
            (DELAY_PING_PONG, "Ping-pong", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(compressor::factory())),
        COMP_ON,
        Gate::Always,
        &[
            (COMP_THRESHOLD, "Threshold", 0.0),
            (COMP_RATIO, "Ratio", 0.0),
            (COMP_ATTACK, "Attack", 0.0),
            (COMP_RELEASE, "Release", 0.0),
            (COMP_GAIN, "Makeup", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(reverb::factory())),
        REVERB_ON,
        Gate::Always,
        &[
            (REVERB_SIZE, "Size", 0.0),
            (REVERB_DECAY, "Decay", 0.0),
            (REVERB_DAMPING, "Damping", 0.0),
            (REVERB_MIX, "Mix", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(eq::factory())),
        EQ_ON,
        Gate::Always,
        &[
            (EQ_LOW_FREQ, "Low shelf freq", 0.0),
            (EQ_LOW_GAIN, "Low shelf gain", 0.0),
            (EQ_HIGH_FREQ, "High shelf freq", 0.0),
            (EQ_HIGH_GAIN, "High shelf gain", 0.0),
        ],
    ),
    (
        Source::Builtin(|| Box::new(filter::factory())),
        FX_FILTER_ON,
        Gate::Always,
        &[
            (FX_FILTER_TYPE, "Mode", 0.0),
            (FX_FILTER_CUTOFF, "Cutoff", 0.0),
            (FX_FILTER_RESONANCE, "Resonance", 0.0),
            (FX_FILTER_MIX, "Mix", 0.0),
        ],
    ),
];

fn missing(name: &str) -> PluginError {
    PluginError::CreateFailed {
        id: crate::ProcessorId::new(PRISM_ID),
        reason: format!("effect parameter {name} is missing"),
    }
}

impl FxChain {
    /// Builds the effects. Allocates; call on the UI thread.
    pub(super) fn new() -> Result<Self, PluginError> {
        let mut units = Vec::with_capacity(UNITS.len());
        let mut routes = Vec::new();
        for (unit, (source, switch, gate, forwarded)) in UNITS.iter().enumerate() {
            let (processor, names): (Box<dyn Processor>, Vec<(String, ParamId)>) = match source {
                Source::Builtin(factory) => {
                    let instance = factory().create(&ProcessorState::default())?;
                    let names = instance
                        .controller
                        .params()
                        .iter()
                        .map(|descriptor| (descriptor.name.to_string(), descriptor.id))
                        .collect();
                    (instance.processor, names)
                }
                Source::Native(build, names) => (
                    build(),
                    names
                        .iter()
                        .enumerate()
                        .map(|(id, name)| ((*name).to_owned(), ParamId(id as u32)))
                        .collect(),
                ),
            };
            for &(param, name, offset) in forwarded.iter() {
                let target = names
                    .iter()
                    .find(|(found, _)| found == name)
                    .ok_or_else(|| missing(name))?
                    .1;
                routes.push(Route {
                    param,
                    unit,
                    target,
                    offset,
                });
            }
            units.push(Unit {
                processor,
                switch: *switch,
                gate: *gate,
                switched: false,
                mode_ok: *gate != Gate::OwnMode,
                on: false,
            });
        }
        Ok(Self {
            units,
            routes,
            scratch: Default::default(),
            applied: FX_DEST_PARAMS.map(|param| PARAMS[param].3),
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
                unit.switched = value > 0.0;
            }
            if param == DIST_MODE {
                let own = value >= 1.0;
                match unit.gate {
                    Gate::Always => {}
                    Gate::ShapeMode => unit.mode_ok = !own,
                    Gate::OwnMode => unit.mode_ok = own,
                }
            }
            let on = unit.switched && unit.mode_ok;
            if on && !unit.on {
                unit.processor.reset();
            }
            unit.on = on;
        }
        if let Some(index) = FX_DEST_PARAMS.iter().position(|id| *id == param) {
            self.applied[index] = value;
        }
        self.forward(param, value);
    }

    fn forward(&mut self, param: usize, value: f64) {
        for route in &self.routes {
            if route.param == param {
                self.units[route.unit]
                    .processor
                    .set_param(route.target, value + route.offset);
            }
        }
    }

    /// Moves the modulated effect parameters to their base values plus
    /// `mods`, sending only the ones that changed.
    pub(super) fn modulate(&mut self, mods: &[f64; FX_DESTS], params: &[f64; PARAM_COUNT]) {
        for (index, (amount, param)) in mods.iter().zip(FX_DEST_PARAMS).enumerate() {
            let base = params[param];
            let spec = PARAMS[param];
            let value = if *amount == 0.0 {
                base
            } else if param == FX_FILTER_CUTOFF {
                base * (amount * MOD_CUTOFF_SEMITONES / SEMITONES_PER_OCTAVE).exp2()
            } else {
                base + amount * (spec.2 - spec.1)
            }
            .clamp(spec.1, spec.2);
            if value != self.applied[index] {
                self.applied[index] = value;
                self.forward(param, value);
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
