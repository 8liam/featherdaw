//! Note-by-note pitch editing of one voice.
//!
//! `detect` follows the pitch of a file and splits it into notes. A
//! `PitchDoc` holds those notes with the edits made to them. `render`
//! resynthesises the audio from the doc with pitch-synchronous overlap-add,
//! which moves pitch and time while the formants stay where they were.

mod config;
mod curve;
mod detect;
mod doc;
mod error;
mod file;
mod marks;
mod psola;
mod segment;
mod sinc;
mod types;

pub use config::{
    AMOUNT_MAX, FORMANT_MAX, GAIN_DB_MAX, GAIN_DB_MIN, KEY_MAX, MAX_FILE_SECONDS, MIN_NOTE_SECONDS,
    TRANSITION_MS_DEFAULT, TRANSITION_MS_MAX,
};
pub use detect::detect;
pub use error::PitchError;
pub use file::{clip_voice, free_output, open_voice, save_render};
pub use marks::VoiceMarks;
pub use psola::{render, render_part};
pub use types::{NoteChange, PitchDoc, PitchNote, PitchSettings, PitchTrack};

#[cfg(test)]
mod tests;
