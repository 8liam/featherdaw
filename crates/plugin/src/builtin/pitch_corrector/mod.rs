//! A realtime pitch corrector: it hears the pitch of a monophonic input and
//! pulls it to the nearest note of a key and scale, or to the MIDI note
//! held on a channel routed to its mixer track.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod pitch_corrector;

#[cfg(test)]
mod tests;

pub use config::PITCH_CORRECTOR_ID;
pub(super) use config::SCALES;

pub mod params {
    //! Parameter ids and the scale rule of the pitch corrector, for its
    //! note keyboard.
    pub use super::config::{
        CUSTOM_SCALE, FALLBACK, FALLBACK_DEFAULT, KEY, KEY_DEFAULT, MIDI_TARGET, NOTE_DEFAULT,
        NOTE_FIRST, PASS_THROUGH, SCALE, SCALE_DEFAULT, TARGET, TARGET_DEFAULT,
    };
    pub use super::pitch_corrector::scale_mask;
}
pub(super) use layout::layout;
pub(super) use pitch_corrector::factory;
