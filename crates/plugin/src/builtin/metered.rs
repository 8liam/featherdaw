//! A factory for effects that report live gain meters and levels to their
//! editor. The processor and its controller share a `GainTap` and a
//! `MeterTap`.

use std::sync::Arc;

use super::dsp::GainTap;
use super::effect::VENDOR;
use super::factory::apply_params;
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::Processor;
use crate::registry::{
    Controller, GainMeter, GainReadout, ProcessorFactory, ProcessorInfo, ProcessorInstance,
    ProcessorKind, Readout,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// Builds an effect around a fresh tap and serves its meters.
pub(super) struct MeteredFactory {
    info: ProcessorInfo,
    params: fn() -> Vec<ParamDescriptor>,
    build: fn(Arc<GainTap>, Arc<MeterTap>) -> Box<dyn Processor>,
    /// Meter names, in tap order.
    labels: &'static [&'static str],
}

/// A factory entry for an effect with gain meters named `labels`.
pub(super) fn metered_factory(
    id: &'static str,
    name: &'static str,
    params: fn() -> Vec<ParamDescriptor>,
    labels: &'static [&'static str],
    build: fn(Arc<GainTap>, Arc<MeterTap>) -> Box<dyn Processor>,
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
        labels,
    }
}

impl ProcessorFactory for MeteredFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = (self.params)();
        let (tap, meter) = (GainTap::new(), MeterTap::shared());
        let mut processor = (self.build)(Arc::clone(&tap), Arc::clone(&meter));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(MeteredController {
                params,
                tap,
                meter,
                labels: self.labels,
            }),
        })
    }
}

/// Serves the parameters and the latest meter values.
struct MeteredController {
    params: Vec<ParamDescriptor>,
    tap: Arc<GainTap>,
    meter: Arc<MeterTap>,
    labels: &'static [&'static str],
}

impl Controller for MeteredController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Gain(GainReadout {
            cycle: self.tap.cycle(),
            meters: std::array::from_fn(|index| {
                self.labels.get(index).map(|label| GainMeter {
                    label,
                    db: self.tap.meter(index),
                })
            }),
        }))
    }
}
