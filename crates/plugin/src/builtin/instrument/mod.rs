//! Shared parameter, voice and DSP primitives for the built-in instruments.

mod dsp;
mod expression;
mod maths;
mod params;
mod pitch_env;
mod voices;

pub(super) use dsp::*;
pub(super) use expression::VoiceExpression;
pub(super) use maths::*;
pub(super) use params::*;
pub(super) use pitch_env::*;
pub(super) use voices::*;

use crate::{ProcessorId, ProcessorInfo, ProcessorKind};

pub(super) fn info(id: &str, name: &str) -> ProcessorInfo {
    ProcessorInfo {
        id: ProcessorId::new(id),
        name: name.into(),
        vendor: "FeatherDAW".into(),
        kind: ProcessorKind::Instrument,
    }
}
