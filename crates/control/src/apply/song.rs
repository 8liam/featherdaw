//! Tempo and time signature.

use studio_core::{Bpm, Edit, SWING_MAX, TEMPO_MAX, TEMPO_MIN, TimeSignature};

use super::types::Built;
use crate::error::{ControlError, Invalid};

pub(super) fn set_tempo(bpm: f64) -> Result<Built, ControlError> {
    if !bpm.is_finite() || !(TEMPO_MIN..=TEMPO_MAX).contains(&bpm) {
        return Err(Invalid::Tempo(bpm).into());
    }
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
