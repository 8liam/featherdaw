//! Slackline's registry entry, parameters and editor-side half.

use std::sync::Arc;

use super::bank::{Lane, SlacklineBank};
use super::config::*;
use super::shared::Shared;
use super::slackline::Slackline;
use crate::builtin::effect::{
    EffectProcessor, VENDOR, ms_linear_param, percent_param, stepped_param, toggle_param,
};
use crate::builtin::factory::apply_params;
use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::registry::{
    Controller, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind, Readout,
};
use crate::state::{ProcessorId, ProcessorState, StateBlob};
use crate::visual::{MeterReading, MeterTap};

/// Registry entry of Slackline.
pub(in crate::builtin) fn factory() -> SlacklineFactory {
    SlacklineFactory(ProcessorInfo {
        id: ProcessorId::new(SLACKLINE_ID),
        name: NAME.to_string(),
        vendor: VENDOR.to_string(),
        kind: ProcessorKind::Effect,
    })
}

pub(super) fn params() -> Vec<ParamDescriptor> {
    let lengths = LENGTHS.map(|(label, _)| label);
    let mix = |id, name| percent_param(id, name, MIX_RANGE, MIX_DEFAULT);
    let key = |id, name, default| stepped_param(id, name, KEY_RANGE, default);
    vec![
        ParamDescriptor::choice(TIME_SLOT, TIME_SLOT_NAME, &SLOT_LABELS, 0),
        ParamDescriptor::choice(VOLUME_SLOT, VOLUME_SLOT_NAME, &SLOT_LABELS, 0),
        ParamDescriptor::choice(LENGTH, LENGTH_NAME, &lengths, LENGTH_DEFAULT),
        ParamDescriptor::choice(TRIGGER, TRIGGER_NAME, &TRIGGERS, TRIGGER_BAR),
        mix(TIME_MIX, TIME_MIX_NAME),
        mix(VOLUME_MIX, VOLUME_MIX_NAME),
        ms_linear_param(
            CROSSFADE,
            CROSSFADE_NAME,
            CROSSFADE_RANGE,
            CROSSFADE_DEFAULT,
        ),
        ms_linear_param(ATTACK, ATTACK_NAME, ATTACK_RANGE, ATTACK_DEFAULT),
        ms_linear_param(RELEASE, RELEASE_NAME, RELEASE_RANGE, RELEASE_DEFAULT),
        key(TIME_KEY, TIME_KEY_NAME, TIME_KEY_DEFAULT),
        key(VOLUME_KEY, VOLUME_KEY_NAME, VOLUME_KEY_DEFAULT),
        ParamDescriptor::choice(HOLD, HOLD_NAME, &HOLDS, HOLD_FOLLOW),
        toggle_param(LATCH, LATCH_NAME, false),
        toggle_param(VELOCITY, VELOCITY_NAME, false),
    ]
}

/// Builds Slackline from its saved curves.
pub(in crate::builtin) struct SlacklineFactory(ProcessorInfo);

impl ProcessorFactory for SlacklineFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.0
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let bank = SlacklineBank::from_blob(&state.blob)?;
        let params = params();
        let shared = Arc::new(Shared::new(&bank));
        let meter = MeterTap::shared();
        let mut processor =
            EffectProcessor::metered(Slackline::new(Arc::clone(&shared)), Arc::clone(&meter));
        apply_params(&mut processor, &params, state);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(SlacklineController {
                params,
                bank,
                shared,
                meter,
            }),
        })
    }
}

/// Serves the parameters, the saved curves and the playheads.
struct SlacklineController {
    params: Vec<ParamDescriptor>,
    bank: SlacklineBank,
    shared: Arc<Shared>,
    meter: Arc<MeterTap>,
}

impl Controller for SlacklineController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(self.bank.to_blob())
    }

    /// Hands changed curves to the running processor, so drawing while the
    /// song plays keeps the record buffer.
    fn load_blob(&mut self, blob: &StateBlob) -> bool {
        let Ok(bank) = SlacklineBank::from_blob(blob) else {
            return false;
        };
        for lane in [Lane::Time, Lane::Volume] {
            let slots = bank.slots(lane).iter().zip(self.bank.slots(lane));
            for (slot, (new, old)) in slots.enumerate() {
                if new != old {
                    self.shared.write(lane, slot, new);
                }
            }
        }
        self.bank = bank;
        true
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }

    fn readout(&self) -> Option<Readout> {
        Some(Readout::Slots(self.shared.readout()))
    }
}
