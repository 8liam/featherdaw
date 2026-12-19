//! The effects: one multi-effect of a selectable type, then the chorus and
//! reverb sends. Most types are other built-in processors driven by the
//! generic FX knobs; the rotary speaker is local. Every unit is built with
//! the instrument, so switching type never allocates.

use std::f64::consts::TAU;

use super::config::*;
use super::params::*;
use crate::builtin::dsp::DelayLine;
use crate::builtin::factory::BuiltinFactory;
use crate::builtin::{chorus, crusher, delay, distortion, dustdeck, flanger, phaser, reverb};
use crate::config::CHANNELS;
use crate::registry::ProcessorFactory;
use crate::{
    ParamId, PluginError, ProcessBlock, ProcessSetup, Processor, ProcessorId, ProcessorState,
    TransportInfo,
};

/// A Xenology parameter forwarded to a unit parameter through a mapping.
#[derive(Clone, Copy)]
struct Route {
    param: usize,
    target: ParamId,
    map: fn(f64) -> f64,
}

struct Unit {
    processor: Box<dyn Processor>,
    routes: Vec<Route>,
}

/// A unit: its factory, the forwarded parameters by name, and fixed values.
type UnitSpec = (
    fn() -> BuiltinFactory,
    &'static [(usize, &'static str, fn(f64) -> f64)],
    &'static [(&'static str, f64)],
);

/// Distortion shape value of the tube shaper.
const TUBE: f64 = 3.0;
/// Overdrive: drive in dB at FX Depth 1, and the output trim that follows it.
const OVERDRIVE_DB: f64 = 36.0;
const OVERDRIVE_TRIM_DB: f64 = -18.0;
/// Bitcrush: bits at FX Depth 0 and 1, and the crusher rate per FX Tone hertz.
const CRUSH_BITS: (f64, f64) = (16.0, 3.0);
const CRUSH_RATE_PER_HZ: f64 = 2.0;
/// Tape echo: fixed drive in dB and modulation depth at FX Depth 1.
const TAPE_DRIVE_DB: f64 = 6.0;
const TAPE_MOD_DEPTH: f64 = 4.0;
/// Lo-Fi tape speed choice (3.75 ips).
const LOFI_SPEED: f64 = 1.0;

/// Units for FX types 1 to 9, in `FX_LABELS` order; `None` is the rotary.
const UNITS: [Option<UnitSpec>; 9] = [
    Some((
        chorus::factory,
        &[
            (FX_RATE, "Rate", |v| v.clamp(0.05, 10.0)),
            (FX_DEPTH, "Depth", |v| v),
            (FX_MIX, "Mix", |v| v),
        ],
        &[],
    )),
    Some((
        phaser::factory,
        &[
            (FX_RATE, "Rate", |v| v.clamp(0.02, 10.0)),
            (FX_DEPTH, "Depth", |v| v),
            (FX_FEEDBACK, "Feedback", |v| v * 0.9),
            (FX_TONE, "Centre", |v| v.clamp(100.0, 8_000.0)),
            (FX_MIX, "Mix", |v| v),
        ],
        &[],
    )),
    Some((
        flanger::factory,
        &[
            (FX_RATE, "Rate", |v| v.clamp(0.02, 5.0)),
            (FX_DEPTH, "Depth", |v| v),
            (FX_FEEDBACK, "Feedback", |v| v * 0.95),
            (FX_MIX, "Mix", |v| v),
        ],
        &[],
    )),
    None,
    Some((
        distortion::factory,
        &[
            (FX_DEPTH, "Drive", |v| v * OVERDRIVE_DB),
            (FX_DEPTH, "Output", |v| v * OVERDRIVE_TRIM_DB),
            (FX_TONE, "Tone", |v| v),
            (FX_MIX, "Mix", |v| v),
        ],
        &[("Shape", TUBE)],
    )),
    Some((
        crusher::factory,
        &[
            (FX_DEPTH, "Bits", |v| {
                CRUSH_BITS.0 + (CRUSH_BITS.1 - CRUSH_BITS.0) * v
            }),
            (FX_TONE, "Rate", |v| v * CRUSH_RATE_PER_HZ),
            (FX_MIX, "Mix", |v| v),
        ],
        &[],
    )),
    Some((
        delay::factory,
        &[
            (FX_TIME, "Time", |v| v),
            (FX_FEEDBACK, "Feedback", |v| v * 0.95),
            (FX_TONE, "Feedback low-pass", |v| v),
            (FX_RATE, "Mod rate", |v| v.clamp(0.05, 10.0)),
            (FX_DEPTH, "Mod depth", |v| v * TAPE_MOD_DEPTH),
            (FX_MIX, "Mix", |v| v),
        ],
        &[("Drive", TAPE_DRIVE_DB), ("Sync", 0.0)],
    )),
    Some((
        delay::factory,
        &[
            (FX_TIME, "Time", |v| v),
            (FX_FEEDBACK, "Feedback", |v| v * 0.95),
            (FX_TONE, "Feedback low-pass", |v| v),
            (FX_MIX, "Mix", |v| v),
        ],
        &[("Ping-pong", 1.0), ("Sync", 0.0)],
    )),
    Some((
        dustdeck::factory,
        &[(FX_DEPTH, "Wear", |v| v), (FX_MIX, "Mix", |v| v)],
        &[("Tape speed", LOFI_SPEED)],
    )),
];

const CHORUS: UnitSpec = (
    chorus::factory,
    &[(CHORUS_RATE, "Rate", |v| v), (CHORUS_DEPTH, "Depth", |v| v)],
    &[("Mix", 1.0)],
);

const REVERB: UnitSpec = (
    reverb::factory,
    &[(REVERB_SIZE, "Size", |v| v), (REVERB_DECAY, "Decay", |v| v)],
    &[("Mix", 1.0)],
);

fn build((factory, forwarded, fixed): &UnitSpec) -> Result<Unit, PluginError> {
    let instance = factory().create(&ProcessorState::default())?;
    let params = instance.controller.params();
    let find = |name: &str| {
        params
            .iter()
            .find(|descriptor| descriptor.name == name)
            .map(|descriptor| descriptor.id)
            .ok_or_else(|| PluginError::CreateFailed {
                id: ProcessorId::new(XENOLOGY_ID),
                reason: format!("effect parameter {name} is missing"),
            })
    };
    let mut routes = Vec::with_capacity(forwarded.len());
    for &(param, name, map) in forwarded.iter() {
        routes.push(Route {
            param,
            target: find(name)?,
            map,
        });
    }
    let mut processor = instance.processor;
    for &(name, value) in fixed.iter() {
        processor.set_param(find(name)?, value);
    }
    Ok(Unit { processor, routes })
}

impl Unit {
    fn set(&mut self, param: usize, value: f64) {
        for route in &self.routes {
            if route.param == param {
                self.processor.set_param(route.target, (route.map)(value));
            }
        }
    }
}

/// A two-rotor speaker: the highs go through a spinning horn (doppler and
/// tremolo), the lows through a slower drum (tremolo only).
struct Rotary {
    line: DelayLine,
    rate: f64,
    horn: f64,
    drum: f64,
    low: f64,
    crossover: f64,
    speed: f64,
    depth: f64,
    mix: f64,
}

impl Rotary {
    fn new() -> Self {
        Self {
            line: DelayLine::default(),
            rate: crate::builtin::instrument::DEFAULT_RATE,
            horn: 0.0,
            drum: 0.0,
            low: 0.0,
            crossover: 0.0,
            speed: 0.8,
            depth: 0.5,
            mix: 0.4,
        }
    }

    fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        self.crossover = 1.0 - (-TAU * ROTARY_CROSSOVER_HZ / rate).exp();
        self.line
            .allocate((ROTARY_BUFFER_MS * 0.001 * rate).ceil() as usize + 2);
    }

    fn reset(&mut self) {
        self.line.clear();
        self.horn = 0.0;
        self.drum = 0.0;
        self.low = 0.0;
    }

    fn set(&mut self, param: usize, value: f64) {
        match param {
            FX_RATE => self.speed = value,
            FX_DEPTH => self.depth = value,
            FX_MIX => self.mix = value,
            _ => {}
        }
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames_per_ms = self.rate * 0.001;
        let horn_step = self.speed / self.rate;
        let drum_step = horn_step * ROTARY_DRUM_RATIO;
        let tremolo = ROTARY_TREMOLO * self.depth;
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            let dry = [f64::from(*left), f64::from(*right)];
            let mono = 0.5 * (dry[0] + dry[1]);
            self.low += (mono - self.low) * self.crossover;
            if self.low.abs() < FLUSH {
                self.low = 0.0;
            }
            let high = mono - self.low;
            self.line.push(high as f32);
            let (sin, cos) = (self.horn * TAU).sin_cos();
            let drum = [(self.drum * TAU).sin(), ((self.drum + 0.25) * TAU).sin()];
            let swing = ROTARY_SWING_MS * self.depth;
            let read = |offset: f64| {
                let ms = ROTARY_BASE_MS + swing * offset;
                f64::from(self.line.read_frac((ms * frames_per_ms) as f32))
            };
            let horn = [
                read(sin) * (1.0 - tremolo * (0.5 + 0.5 * cos)),
                read(-sin) * (1.0 - tremolo * (0.5 - 0.5 * cos)),
            ];
            let drum_gain = drum.map(|drum| 1.0 - tremolo * (0.5 + 0.5 * drum));
            for (channel, sample) in [&mut *left, &mut *right].into_iter().enumerate() {
                let wet = horn[channel] + self.low * drum_gain[channel];
                *sample = (dry[channel] + (wet - dry[channel]) * self.mix) as f32;
            }
            self.horn = (self.horn + horn_step).fract();
            self.drum = (self.drum + drum_step).fract();
        }
    }
}

pub(super) struct Fx {
    units: Vec<Option<Unit>>,
    rotary: Rotary,
    chorus: Unit,
    reverb: Unit,
    kind: usize,
    chorus_send: f64,
    reverb_send: f64,
    scratch: [Vec<f32>; CHANNELS],
    /// A send's wet output, added to the dry signal at the send level.
    wet: [Vec<f32>; CHANNELS],
}

impl Fx {
    /// Builds every unit. Allocates; call off the audio thread.
    pub(super) fn new() -> Result<Self, PluginError> {
        let mut units = Vec::with_capacity(UNITS.len());
        for spec in &UNITS {
            units.push(spec.as_ref().map(build).transpose()?);
        }
        Ok(Self {
            units,
            rotary: Rotary::new(),
            chorus: build(&CHORUS)?,
            reverb: build(&REVERB)?,
            kind: 0,
            chorus_send: 0.0,
            reverb_send: 0.0,
            scratch: Default::default(),
            wet: Default::default(),
        })
    }

    pub(super) fn prepare(&mut self, setup: &ProcessSetup) {
        let units = self.units.iter_mut().flatten();
        for unit in units.chain([&mut self.chorus, &mut self.reverb]) {
            unit.processor.prepare(setup);
        }
        self.rotary.prepare(f64::from(setup.sample_rate.max(1)));
        self.scratch = std::array::from_fn(|_| vec![0.0; setup.max_block_frames.max(1)]);
        self.wet = std::array::from_fn(|_| vec![0.0; setup.max_block_frames.max(1)]);
    }

    pub(super) fn reset(&mut self) {
        let units = self.units.iter_mut().flatten();
        for unit in units.chain([&mut self.chorus, &mut self.reverb]) {
            unit.processor.reset();
        }
        self.rotary.reset();
    }

    /// Forwards a Xenology parameter. Switching type clears the new unit.
    pub(super) fn set(&mut self, param: usize, value: f64) {
        match param {
            FX_TYPE => {
                let kind = value as usize;
                if kind != self.kind {
                    self.kind = kind;
                    if kind == FX_ROTARY {
                        self.rotary.reset();
                    } else if let Some(Some(unit)) = kind.checked_sub(1).map(|i| &mut self.units[i])
                    {
                        unit.processor.reset();
                    }
                }
            }
            CHORUS_SEND => self.chorus_send = value,
            REVERB_SEND => self.reverb_send = value,
            _ => {}
        }
        self.rotary.set(param, value);
        let units = self.units.iter_mut().flatten();
        for unit in units.chain([&mut self.chorus, &mut self.reverb]) {
            unit.set(param, value);
        }
    }

    /// Whether any effect runs.
    fn active(&self) -> bool {
        self.kind != 0 || self.chorus_send > 0.0 || self.reverb_send > 0.0
    }

    /// Runs the multi-effect over `left` and `right` in place, then adds
    /// each send's wet signal at its send level.
    pub(super) fn process(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        transport: TransportInfo,
    ) {
        let chunk = self.scratch[0].len();
        if chunk == 0 || !self.active() {
            return;
        }
        if self.kind == FX_ROTARY {
            self.rotary.process(left, right);
        }
        let [scratch_left, scratch_right] = &mut self.scratch;
        let selected = self
            .kind
            .checked_sub(1)
            .and_then(|index| self.units.get_mut(index))
            .and_then(Option::as_mut);
        if let Some(unit) = selected {
            for (left, right) in left.chunks_mut(chunk).zip(right.chunks_mut(chunk)) {
                let frames = left.len();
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
        let mut sends = [
            (&mut self.chorus, self.chorus_send),
            (&mut self.reverb, self.reverb_send),
        ];
        let [wet_left, wet_right] = &mut self.wet;
        for (left, right) in left.chunks_mut(chunk).zip(right.chunks_mut(chunk)) {
            let frames = left.len();
            scratch_left[..frames].copy_from_slice(left);
            scratch_right[..frames].copy_from_slice(right);
            for (unit, send) in sends.iter_mut() {
                if *send <= 0.0 {
                    continue;
                }
                let mut block = ProcessBlock {
                    frames,
                    inputs: [&scratch_left[..frames], &scratch_right[..frames]],
                    outputs: [&mut wet_left[..frames], &mut wet_right[..frames]],
                    sidechain: None,
                    events: &[],
                    transport,
                };
                unit.processor.process(&mut block);
                let level = *send as f32;
                for (out, wet) in left.iter_mut().zip(&wet_left[..frames]) {
                    *out += wet * level;
                }
                for (out, wet) in right.iter_mut().zip(&wet_right[..frames]) {
                    *out += wet * level;
                }
            }
        }
    }
}
