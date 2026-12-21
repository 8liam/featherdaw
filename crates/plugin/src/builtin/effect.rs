//! Shared plumbing for stereo effects: a small trait, the `Processor` wrapper
//! that handles events and unprepared state, and parameter shorthands.

use std::sync::Arc;

use super::factory::{BuiltinFactory, MeteredFactory};
use super::segments::{self, Segmented};
use crate::config::CHANNELS;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamKind, ParamUnit};
use crate::processor::{EventKind, ProcessBlock, ProcessSetup, Processor, TransportInfo};
use crate::registry::{ProcessorInfo, ProcessorKind};
use crate::state::ProcessorId;
use crate::visual::{MeterBlock, MeterTap};

/// Maker shown for built-ins.
pub(super) const VENDOR: &str = "FeatherDAW";
/// Rate assumed until `prepare` is called.
pub(super) const DEFAULT_SAMPLE_RATE: f64 = 48_000.0;

/// The DSP half of an effect. Everything is allocated in `prepare`.
pub(super) trait Effect: Send {
    /// Allocates for `sample_rate` and recomputes coefficients.
    fn prepare(&mut self, sample_rate: f64, max_block_frames: usize);
    /// Clears memory, keeps parameters.
    fn reset(&mut self);
    /// Sets one parameter by its id. Unknown ids are ignored. NaN never
    /// arrives: the wrapper drops it.
    fn set_param(&mut self, id: u32, value: f64);
    /// Renders equally long slices.
    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        transport: &TransportInfo,
    );
    /// Renders with a sidechain (key) signal of the same length, if the
    /// block has one. Only effects whose `sidechain_input` is true override it.
    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _sidechain: Option<[&[f32]; CHANNELS]>,
        transport: &TransportInfo,
    ) {
        self.render(inputs, outputs, transport);
    }
    /// Whether the effect has a sidechain input bus.
    fn sidechain_input(&self) -> bool {
        false
    }
    /// Whether the effect reads note events. Only effects that return true
    /// get forwarded notes, through `note`.
    fn accepts_notes(&self) -> bool {
        false
    }
    /// Applies a note event (note on, note off, all notes off or pitch
    /// bend) between rendered slices, on its frame.
    fn note(&mut self, _kind: &EventKind) {}
    /// Frames of delay added to the signal.
    fn latency(&self) -> u32 {
        0
    }
    /// The most gain reduction since the last call, in decibels, for the
    /// editor's meter. Dynamics effects track it while they render; others
    /// report 0.
    fn take_reduction_db(&mut self) -> f32 {
        0.0
    }
}

/// Wraps an `Effect` as a `Processor`.
pub(super) struct EffectProcessor<E: Effect> {
    effect: E,
    prepared: bool,
    transport: TransportInfo,
    /// Where the editor's meters read the levels, for metered effects.
    meter: Option<Arc<MeterTap>>,
}

impl<E: Effect> EffectProcessor<E> {
    pub(super) fn new(effect: E) -> Self {
        Self {
            effect,
            prepared: false,
            transport: TransportInfo::default(),
            meter: None,
        }
    }

    /// Wraps `effect` and publishes its levels to `meter` after each slice.
    pub(super) fn metered(effect: E, meter: Arc<MeterTap>) -> Self {
        Self {
            meter: Some(meter),
            ..Self::new(effect)
        }
    }
}

impl<E: Effect> Segmented for EffectProcessor<E> {
    fn event(&mut self, kind: &EventKind) {
        match *kind {
            EventKind::Param { id, value } => Processor::set_param(self, id, value),
            _ => self.effect.note(kind),
        }
    }

    fn render(&mut self, inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]) {
        self.render_keyed(inputs, outputs, None);
    }

    fn render_keyed(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        sidechain: Option<[&[f32]; CHANNELS]>,
    ) {
        if !self.prepared {
            for (input, output) in inputs.into_iter().zip(outputs) {
                output.copy_from_slice(input);
            }
            return;
        }
        let [left, right] = outputs;
        self.effect.render_keyed(
            inputs,
            [&mut *left, &mut *right],
            sidechain,
            &self.transport,
        );
        if let Some(meter) = &self.meter {
            meter.record(MeterBlock {
                input: inputs,
                output: [&*left, &*right],
                reduction_db: self.effect.take_reduction_db(),
            });
        }
    }
}

impl<E: Effect> Processor for EffectProcessor<E> {
    fn prepare(&mut self, setup: &ProcessSetup) {
        self.effect
            .prepare(f64::from(setup.sample_rate.max(1)), setup.max_block_frames);
        if let Some(meter) = &self.meter {
            meter.set_sample_rate(f64::from(setup.sample_rate.max(1)));
        }
        self.prepared = true;
    }

    fn reset(&mut self) {
        self.effect.reset();
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.transport = block.transport;
        segments::run(self, block);
    }

    fn set_param(&mut self, id: ParamId, value: f64) {
        // A NaN would survive every `clamp` and poison the signal, or panic
        // where it becomes a clamp bound, so the last good value stays.
        if !value.is_nan() {
            self.effect.set_param(id.0, value);
        }
    }

    fn latency(&self) -> u32 {
        self.effect.latency()
    }

    fn sidechain_input(&self) -> bool {
        self.effect.sidechain_input()
    }

    fn accepts_notes(&self) -> bool {
        self.effect.accepts_notes()
    }
}

/// A factory entry for an effect.
pub(super) fn effect_factory(
    id: &'static str,
    name: &'static str,
    params: fn() -> Vec<ParamDescriptor>,
    build: fn() -> Box<dyn Processor>,
) -> BuiltinFactory {
    BuiltinFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(id),
            name: name.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
        params,
        build,
    }
}

/// A factory entry for an effect whose editor shows live meters. `build`
/// gets the tap the controller reads; wrap the effect with
/// [`EffectProcessor::metered`].
pub(super) fn metered_effect_factory(
    id: &'static str,
    name: &'static str,
    params: fn() -> Vec<ParamDescriptor>,
    build: fn(Arc<MeterTap>) -> Box<dyn Processor>,
) -> MeteredFactory {
    MeteredFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(id),
            name: name.to_string(),
            vendor: VENDOR.to_string(),
            kind: ProcessorKind::Effect,
        },
        params,
        build,
    }
}

/// A linear decibel parameter.
pub(super) fn db_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Decibels,
        ParamCurve::Linear,
    )
}

/// A logarithmic frequency parameter.
pub(super) fn hz_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Hertz,
        ParamCurve::Logarithmic,
    )
}

/// A millisecond parameter with a logarithmic knob.
pub(super) fn ms_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Milliseconds,
        ParamCurve::Logarithmic,
    )
}

/// A millisecond parameter that can reach zero, so with a linear knob.
pub(super) fn ms_linear_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Milliseconds,
        ParamCurve::Linear,
    )
}

/// A 0 to 1 amount shown as a percentage.
pub(super) fn percent_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )
}

/// A plain number with a linear knob.
pub(super) fn number_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        range,
        default,
        ParamUnit::None,
        ParamCurve::Linear,
    )
}

/// A whole-number parameter.
pub(super) fn stepped_param(
    id: u32,
    name: &'static str,
    range: (f64, f64),
    default: f64,
) -> ParamDescriptor {
    ParamDescriptor {
        id: ParamId(id),
        name: name.into(),
        min: range.0,
        max: range.1,
        default,
        kind: ParamKind::Stepped {
            unit: ParamUnit::None,
        },
    }
}

/// An on/off switch.
pub(super) fn toggle_param(id: u32, name: &'static str, default: bool) -> ParamDescriptor {
    ParamDescriptor {
        id: ParamId(id),
        name: name.into(),
        min: 0.0,
        max: 1.0,
        default: f64::from(u8::from(default)),
        kind: ParamKind::Toggle,
    }
}

/// Whether a sidechain source choice selects the external input.
pub(super) fn is_external(value: f64, external: usize) -> bool {
    value.round() as usize == external
}

/// The level a detector sees at `frame`: the loudest side of the input, or
/// of the sidechain when `external`. External with no sidechain is silence.
pub(super) fn detector_level(
    external: bool,
    sidechain: Option<[&[f32]; CHANNELS]>,
    frame: usize,
    left: f32,
    right: f32,
) -> f32 {
    match (external, sidechain) {
        (false, _) => left.abs().max(right.abs()),
        (true, Some([key_left, key_right])) => {
            let at = |key: &[f32]| key.get(frame).map_or(0.0, |sample| sample.abs());
            at(key_left).max(at(key_right))
        }
        (true, None) => 0.0,
    }
}

/// `value` as a switch state.
pub(super) fn is_on(value: f64) -> bool {
    value >= 0.5
}
