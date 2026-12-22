//! The equaliser processor.

use std::sync::Arc;

use super::config::*;
use super::response::BandSettings;
use crate::PluginError;
use crate::builtin::dsp::{Biquad, SmoothedParam, SpectrumTap, db_to_lin};
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, db_param, effect_factory, hz_param,
    is_on, number_param, toggle_param,
};
use crate::builtin::factory::{BuiltinFactory, apply_params};
use crate::config::CHANNELS;
use crate::layout::CurvePoints;
use crate::param::ParamDescriptor;
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry of the equaliser.
pub(in crate::builtin) fn factory() -> EqFactory {
    EqFactory(ProcessorInfo {
        id: ProcessorId::new(EQ_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

/// The plain factory, for racks that embed the EQ without an editor. Its
/// spectrum tap is written but never read.
pub(in crate::builtin) fn rack_factory() -> BuiltinFactory {
    effect_factory(EQ_ID, NAME, params, || {
        Box::new(EffectProcessor::new(Eq::new(SpectrumTap::new())))
    })
}

/// Creates the processor and its controller around one spectrum tap.
pub(in crate::builtin) struct EqFactory(ProcessorInfo);

impl ProcessorFactory for EqFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let tap = SpectrumTap::new();
        let meter = MeterTap::shared();
        let mut processor = EffectProcessor::metered(Eq::new(Arc::clone(&tap)), Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(EqController { params, tap, meter }),
        })
    }
}

/// Serves the parameters, the live spectrum of the output and the meters.
struct EqController {
    params: Vec<ParamDescriptor>,
    tap: Arc<SpectrumTap>,
    meter: Arc<MeterTap>,
}

impl Controller for EqController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn spectrum(&self) -> Option<CurvePoints> {
        Some(self.tap.spectrum())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }
}

fn params() -> Vec<ParamDescriptor> {
    let mut list = Vec::new();
    for (index, (spec, names)) in BANDS.iter().zip(BAND_NAMES).enumerate() {
        let base = index as u32 * BAND_STRIDE;
        list.push(hz_param(base + FREQ, names[0], FREQ_RANGE, spec.freq));
        if spec.kind.has_gain() {
            list.push(db_param(base + GAIN, names[1], GAIN_RANGE, 0.0));
        }
        list.push(number_param(base + Q, names[2], Q_RANGE, spec.q));
        list.push(toggle_param(base + ON, names[3], spec.on));
    }
    list.push(db_param(OUTPUT, OUTPUT_NAME, OUTPUT_RANGE, 0.0));
    // Added later: every band can take any type, so cuts gain a gain control.
    for (index, (spec, names)) in BANDS.iter().zip(BAND_NAMES).enumerate() {
        let base = index as u32 * BAND_STRIDE;
        if !spec.kind.has_gain() {
            list.push(db_param(base + GAIN, names[1], GAIN_RANGE, 0.0));
        }
        list.push(ParamDescriptor::choice(
            base + TYPE,
            names[4],
            &TYPE_LABELS,
            spec.kind.index(),
        ));
        list.push(ParamDescriptor::choice(
            base + SLOPE,
            names[5],
            &SLOPE_LABELS,
            SLOPE_DEFAULT,
        ));
    }
    list
}

#[derive(Clone)]
struct Band {
    settings: BandSettings,
    on: bool,
    stages: usize,
    filters: [[Biquad; MAX_STAGES]; CHANNELS],
}

impl Band {
    fn new(spec: &BandSpec) -> Self {
        Self {
            settings: BandSettings {
                kind: spec.kind,
                freq: spec.freq,
                gain: 0.0,
                q: spec.q,
                slope: SLOPE_DEFAULT,
            },
            on: spec.on,
            stages: 1,
            filters: [[Biquad::new(); MAX_STAGES]; CHANNELS],
        }
    }

    fn update(&mut self, rate: f64) {
        let stages = self.settings.stages();
        if stages != self.stages {
            // New stages start from silence.
            self.filters.iter_mut().flatten().for_each(Biquad::reset);
            self.stages = stages;
        }
        let coeffs = self.settings.coeffs(rate);
        for channel in &mut self.filters {
            for (filter, coeffs) in channel.iter_mut().zip(coeffs) {
                filter.set(coeffs);
            }
        }
    }

    /// One frame of both channels. They are independent, so running them
    /// side by side lets the two filter chains overlap.
    #[inline]
    fn process(&mut self, [mut left, mut right]: [f32; CHANNELS]) -> [f32; CHANNELS] {
        let [left_filters, right_filters] = &mut self.filters;
        for (left_filter, right_filter) in left_filters[..self.stages]
            .iter_mut()
            .zip(&mut right_filters[..self.stages])
        {
            left = left_filter.process(left);
            right = right_filter.process(right);
        }
        [left, right]
    }
}

pub(super) struct Eq {
    rate: f64,
    bands: [Band; 7],
    output: SmoothedParam,
    tap: Arc<SpectrumTap>,
}

impl Eq {
    pub(super) fn new(tap: Arc<SpectrumTap>) -> Self {
        let mut eq = Self {
            rate: DEFAULT_SAMPLE_RATE,
            bands: std::array::from_fn(|index| Band::new(&BANDS[index])),
            output: SmoothedParam::new(1.0),
            tap,
        };
        eq.update_all();
        eq
    }

    fn update_all(&mut self) {
        let rate = self.rate;
        self.bands.iter_mut().for_each(|band| band.update(rate));
    }
}

impl Effect for Eq {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.output.set_rate(sample_rate);
        self.output.snap();
        self.rate = sample_rate;
        self.tap.set_rate(sample_rate);
        self.update_all();
        self.reset();
    }

    fn reset(&mut self) {
        for band in &mut self.bands {
            band.filters.iter_mut().flatten().for_each(Biquad::reset);
        }
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if id == OUTPUT {
            self.output
                .set(db_to_lin(value.clamp(OUTPUT_RANGE.0, OUTPUT_RANGE.1) as f32));
            return;
        }
        let (index, offset) = ((id / BAND_STRIDE) as usize, id % BAND_STRIDE);
        let rate = self.rate;
        let Some(band) = self.bands.get_mut(index) else {
            return;
        };
        let settings = &mut band.settings;
        match offset {
            FREQ => settings.freq = value.clamp(FREQ_RANGE.0, FREQ_RANGE.1),
            GAIN => settings.gain = value.clamp(GAIN_RANGE.0, GAIN_RANGE.1),
            Q => settings.q = value.clamp(Q_RANGE.0, Q_RANGE.1),
            ON => band.on = is_on(value),
            TYPE => settings.kind = BandKind::from_value(value),
            SLOPE => settings.slope = value.round().clamp(0.0, (MAX_STAGES - 1) as f64) as usize,
            _ => return,
        }
        band.update(rate);
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        mut outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        // Band by band over the whole stretch, both channels at once: each
        // filter sees the same samples in the same order as frame by frame.
        let [in_left, in_right] = inputs;
        let [out_left, out_right] = &mut outputs;
        let frames = in_left
            .len()
            .min(in_right.len())
            .min(out_left.len())
            .min(out_right.len());
        let (out_left, out_right) = (&mut out_left[..frames], &mut out_right[..frames]);
        out_left.copy_from_slice(&in_left[..frames]);
        out_right.copy_from_slice(&in_right[..frames]);
        for band in self.bands.iter_mut().filter(|band| band.on) {
            for (left, right) in out_left.iter_mut().zip(out_right.iter_mut()) {
                [*left, *right] = band.process([*left, *right]);
            }
            band.filters
                .iter_mut()
                .flatten()
                .for_each(|filter| filter.flush(FLUSH));
        }
        for (frame, (left, right)) in out_left.iter_mut().zip(out_right.iter_mut()).enumerate() {
            let gain = self.output.peek(frame);
            *left *= gain;
            *right *= gain;
        }
        self.output.advance(inputs[0].len());
        let [left, right] = &outputs;
        self.tap.push([left, right]);
    }
}
