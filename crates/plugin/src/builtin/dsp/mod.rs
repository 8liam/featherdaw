//! Small DSP building blocks shared by the built-in effects.

mod allpass;
mod biquad;
mod config;
mod delay_line;
mod follower;
mod formant;
mod gain_tap;
mod lfo;
mod pitch_detector;
mod smoothed;
mod spectrum;
mod sync;
mod tap_shifter;
mod util;

pub(super) use allpass::Allpass;
pub(super) use biquad::{Biquad, Coeffs};
pub(super) use config::*;
pub(super) use delay_line::DelayLine;
pub(super) use follower::{Follower, saturate};
pub(super) use formant::FormantWarp;
pub(super) use gain_tap::GainTap;
pub(super) use lfo::{Lfo, PhaseOffset, phase_offset};
pub use pitch_detector::{Pitch, PitchDetector};
pub(super) use smoothed::{SmoothedParam, control_block};
pub(super) use spectrum::SpectrumTap;
pub(super) use sync::{NOTE_BEATS, NOTE_LABELS, note_index, note_seconds, synced_rate};
pub(super) use tap_shifter::TapShifter;
pub(super) use util::{
    DcBlocker, db_to_lin, flush_denormal, lin_to_db, ms_to_frames, one_pole_coef, time_coef,
};
