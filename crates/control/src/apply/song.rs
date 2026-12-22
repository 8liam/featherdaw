//! Tempo and time signature.

use studio_core::{Bpm, Edit, MpeSettings, Project, SWING_MAX, TimeSignature};

use super::types::Built;
use crate::error::{ControlError, Invalid};
use crate::model::MpeModeSpec;

pub(super) fn set_tempo(bpm: f64) -> Result<Built, ControlError> {
    let bpm = super::validate::tempo(bpm)?;
    Ok(Built::done(vec![Edit::SetTempo { tempo: Bpm(bpm) }]))
}

pub(super) fn set_time_signature(numerator: u8, denominator: u8) -> Result<Built, ControlError> {
    let signature = TimeSignature {
        numerator,
        denominator,
    };
    if !signature.is_valid() {
        return Err(Invalid::TimeSignature(numerator, denominator).into());
    }
    Ok(Built::done(vec![Edit::SetTimeSignature { signature }]))
}

pub(super) fn set_swing(amount: f32) -> Result<Built, ControlError> {
    if !amount.is_finite() || !(0.0..=SWING_MAX).contains(&amount) {
        return Err(Invalid::Swing(amount).into());
    }
    Ok(Built::done(vec![Edit::SetSwing { swing: amount }]))
}

pub(super) fn set_mpe(
    project: &Project,
    mode: Option<MpeModeSpec>,
    members: Option<u8>,
    bend_range: Option<u8>,
) -> Result<Built, ControlError> {
    let current = project.mpe;
    let mpe = MpeSettings {
        mode: mode.map_or(current.mode, Into::into),
        members: members.unwrap_or(current.members),
        bend_range: bend_range.unwrap_or(current.bend_range),
    };
    if !mpe.is_valid() {
        return Err(Invalid::Mpe.into());
    }
    Ok(Built::done(vec![Edit::SetMpe { mpe }]))
}
