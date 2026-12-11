//! Reading and writing `.mid` files on disk.

use std::path::Path;

use studio_core::Project;

use super::convert::{file_from_song, song_from_file};
use super::export::{MidiScope, midi_song};
use super::read::parse_midi;
use super::types::{MidiError, MidiSong};
use super::write::write_midi;
use crate::ProjectError;

fn midi_error(path: &Path, source: MidiError) -> ProjectError {
    ProjectError::Midi {
        path: path.to_path_buf(),
        source,
    }
}

/// Reads a `.mid` file as a song in project ticks. Fails when it has no notes.
pub fn load_midi(path: &Path) -> Result<MidiSong, ProjectError> {
    let bytes = std::fs::read(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let file = parse_midi(&bytes).map_err(|error| midi_error(path, error))?;
    let song = song_from_file(&file);
    if song.parts.is_empty() {
        return Err(midi_error(path, MidiError::NoNotes));
    }
    Ok(song)
}

/// Writes `scope` of `project` to a type 1 `.mid` file and returns what was
/// written. `None` when the pattern does not exist.
pub fn save_midi(
    project: &Project,
    scope: MidiScope,
    path: &Path,
) -> Result<Option<MidiSong>, ProjectError> {
    let Some(song) = midi_song(project, scope) else {
        return Ok(None);
    };
    let bytes = write_midi(&file_from_song(&song));
    std::fs::write(path, bytes).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Some(song))
}
