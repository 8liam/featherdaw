//! Standard MIDI Files: reading, writing and conversion to project notes.

pub mod config;
mod convert;
mod export;
mod files;
mod read;
mod score_log;
mod types;
mod write;

pub use convert::{
    bpm_from_micros, file_from_song, micros_from_bpm, song_from_file, to_project_ticks,
};
pub use export::{MidiScope, midi_song};
pub use files::{load_midi, save_midi};
pub use read::parse_midi;
pub use score_log::ScoreLog;
pub use types::*;
pub use write::write_midi;

/// Whether `path` names a Standard MIDI File by its extension.
pub fn is_midi_file(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            config::MIDI_FILE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
mod tests;
