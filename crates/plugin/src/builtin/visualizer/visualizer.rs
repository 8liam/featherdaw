//! The pass-through processor that feeds a visual tap, and its factories.

use std::sync::Arc;

use super::config::*;
use crate::builtin::effect::{
    DEFAULT_SAMPLE_RATE, Effect, EffectProcessor, VENDOR, db_param, ms_param, percent_param,
};
use crate::builtin::factory::apply_params;
use crate::config::CHANNELS;
use crate::error::PluginError;
use crate::param::{ParamCurve, ParamDescriptor, ParamUnit};
use crate::processor::TransportInfo;
use crate::registry::{
    Controller, ParamController, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{Levels, VisualTap};

/// Registry entry of the Visualizer.
pub(in crate::builtin) fn visualizer_factory() -> VisualFactory {
    VisualFactory::new(VISUALIZER_ID, VISUALIZER_NAME, visualizer_params)
}

/// Registry entry of the Spectrum Analyzer.
pub(in crate::builtin) fn spectrum_factory() -> VisualFactory {
    VisualFactory::new(SPECTRUM_ID, SPECTRUM_NAME, spectrum_params)
}

fn release() -> ParamDescriptor {
    ms_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT)
}

fn range() -> ParamDescriptor {
    db_param(RANGE, RANGE_NAME, RANGE_RANGE, RANGE_DEFAULT)
}

fn visualizer_params() -> Vec<ParamDescriptor> {
    vec![
        ms_param(
            SCOPE_TIME,
            SCOPE_TIME_NAME,
            SCOPE_TIME_RANGE,
            SCOPE_TIME_DEFAULT,
        ),
        release(),
        range(),
    ]
}

fn spectrum_params() -> Vec<ParamDescriptor> {
    vec![
        range(),
        ParamDescriptor::continuous(
            TILT,
            TILT_NAME,
            TILT_RANGE,
            TILT_DEFAULT,
            ParamUnit::Decibels,
            ParamCurve::Linear,
        ),
        percent_param(SPEED, SPEED_NAME, SPEED_RANGE, SPEED_DEFAULT),
        release(),
    ]
}

/// Creates a processor and a controller that share one tap.
pub(in crate::builtin) struct VisualFactory {
    info: ProcessorInfo,
    params: fn() -> Vec<ParamDescriptor>,
}

impl VisualFactory {
    fn new(id: &'static str, name: &'static str, params: fn() -> Vec<ParamDescriptor>) -> Self {
        Self {
            info: ProcessorInfo {
                id: ProcessorId::new(id),
                name: name.to_string(),
                vendor: VENDOR.to_string(),
                kind: ProcessorKind::Effect,
            },
            params,
        }
    }
}

impl ProcessorFactory for VisualFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = (self.params)();
        let tap = Arc::new(VisualTap::default());
        let mut processor: Box<dyn crate::processor::Processor> =
            Box::new(EffectProcessor::new(Visual::new(Arc::clone(&tap))));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(VisualController {
                params: ParamController::new(params),
                tap,
            }),
        })
    }
}

/// A parameter controller that also hands out the tap.
struct VisualController {
    params: ParamController,
    tap: Arc<VisualTap>,
}

impl Controller for VisualController {
    fn params(&self) -> &[ParamDescriptor] {
        self.params.params()
    }

    fn visual_tap(&self) -> Option<Arc<VisualTap>> {
        Some(Arc::clone(&self.tap))
    }
}

/// Copies its input to its output and publishes it to the tap.
pub(super) struct Visual {
    tap: Arc<VisualTap>,
    rate: f64,
    release_ms: f64,
    peak: [f32; CHANNELS],
    mean_square: [f32; CHANNELS],
}

impl Visual {
    pub(super) fn new(tap: Arc<VisualTap>) -> Self {
        Self {
            tap,
            rate: DEFAULT_SAMPLE_RATE,
            release_ms: RELEASE_DEFAULT,
            peak: [0.0; CHANNELS],
            mean_square: [0.0; CHANNELS],
        }
    }
}

impl Effect for Visual {
    fn prepare(&mut self, sample_rate: f64, _max_block_frames: usize) {
        self.rate = sample_rate;
        // Saturating float to integer cast of a positive rate.
        self.tap.set_sample_rate(sample_rate.round() as u32);
        self.reset();
    }

    fn reset(&mut self) {
        self.peak = [0.0; CHANNELS];
        self.mean_square = [0.0; CHANNELS];
        self.tap.set_levels(Levels::default());
    }

    fn set_param(&mut self, id: u32, value: f64) {
        if id == RELEASE {
            self.release_ms = value;
        }
    }

    fn render(
        &mut self,
        inputs: [&[f32]; CHANNELS],
        outputs: [&mut [f32]; CHANNELS],
        _transport: &TransportInfo,
    ) {
        let frames = inputs[0].len();
        let release_frames = (self.release_ms / 1000.0 * self.rate).max(1.0);
        let fall = (-(frames as f64) / release_frames).exp() as f32;
        let average = (1.0 / (RMS_SECONDS * self.rate).max(1.0)) as f32;
        for (channel, (input, output)) in inputs.into_iter().zip(outputs).enumerate() {
            output.copy_from_slice(input);
            let block_peak = input.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
            self.peak[channel] = block_peak.max(self.peak[channel] * fall);
            let mean_square = &mut self.mean_square[channel];
            for sample in input {
                *mean_square += average * (sample * sample - *mean_square);
            }
            if !mean_square.is_normal() {
                *mean_square = 0.0;
            }
        }
        self.tap.write(inputs[0], inputs[1]);
        self.tap.set_levels(Levels {
            peak: self.peak,
            rms: [self.mean_square[0].sqrt(), self.mean_square[1].sqrt()],
        });
    }
}
