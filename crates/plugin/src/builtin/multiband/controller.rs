//! The registry entry and the UI-thread half: parameters, meters, a gain
//! meter per band and the output spectrum, all read from atomics.

use std::sync::Arc;

use super::config::{METER_LABELS, MULTIBAND_ID, NAME};
use super::multiband::{Multiband, params};
use crate::builtin::dsp::{GainTap, SpectrumTap};
use crate::builtin::effect::{EffectProcessor, VENDOR};
use crate::builtin::factory::apply_params;
use crate::error::PluginError;
use crate::layout::CurvePoints;
use crate::param::ParamDescriptor;
use crate::registry::{
    Controller, GainMeter, GainReadout, ProcessorFactory, ProcessorInfo, ProcessorInstance,
    ProcessorKind, Readout,
};
use crate::state::{ProcessorId, ProcessorState};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry, with live meters for the editor.
pub(in crate::builtin) fn factory() -> MultibandFactory {
    MultibandFactory(ProcessorInfo {
        id: ProcessorId::new(MULTIBAND_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

/// Creates the processor and its controller around shared taps.
pub(in crate::builtin) struct MultibandFactory(ProcessorInfo);

impl ProcessorFactory for MultibandFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = params();
        let gains = GainTap::new();
        let spectrum = SpectrumTap::new();
        let meter = MeterTap::shared();
        let effect = Multiband::new(Arc::clone(&gains), Arc::clone(&spectrum));
        let mut processor = EffectProcessor::metered(effect, Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(MultibandController {
                params,
                gains,
                spectrum,
                meter,
            }),
        })
    }
}

/// Serves the parameters and the live displays.
struct MultibandController {
    params: Vec<ParamDescriptor>,
    gains: Arc<GainTap>,
    spectrum: Arc<SpectrumTap>,
    meter: Arc<MeterTap>,
}

impl Controller for MultibandController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn spectrum(&self) -> Option<CurvePoints> {
        Some(self.spectrum.spectrum())
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Gain(GainReadout {
            cycle: None,
            meters: std::array::from_fn(|band| {
                let label = METER_LABELS.get(band)?;
                let db = self.gains.meter(band);
                // The processor marks bands not in use with NaN.
                (!db.is_nan()).then_some(GainMeter { label, db })
            }),
        }))
    }
}
