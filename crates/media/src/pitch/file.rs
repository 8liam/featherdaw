//! Opening and writing files for the pitch editor.

use std::path::{Path, PathBuf};

use super::config::{MAX_FILE_SECONDS, MAX_NAME_TRIES, RENDER_SUFFIX};
use super::detect::detect;
use super::error::PitchError;
use super::psola::render;
use super::types::PitchDoc;
use crate::edit::{
    AudioDoc, AudioEditError, EditReport, SAVE_EXTENSION, check_output, load_audio, save_wav,
};
use crate::probe_info;

/// Decodes `path` at its own rate and detects its notes. Slow: run it off
/// the UI thread.
pub fn open_voice(path: &Path) -> Result<(AudioDoc, PitchDoc), PitchError> {
    let info = probe_info(path).map_err(AudioEditError::from)?;
    if info.duration_secs > MAX_FILE_SECONDS {
        return Err(PitchError::TooLong(info.duration_secs));
    }
    let audio = load_audio(path)?;
    let doc = detect(&audio);
    Ok((audio, doc))
}

/// Renders `doc` over `audio`, decoded from `source`, into a new WAV at
/// `output`. An existing file is never replaced.
pub fn save_render(
    audio: &AudioDoc,
    doc: &PitchDoc,
    source: &Path,
    output: &Path,
) -> Result<EditReport, PitchError> {
    check_output(Some(source), output, false)?;
    if output.exists() {
        return Err(AudioEditError::OutputExists(output.to_path_buf()).into());
    }
    let rendered = render(audio, doc);
    save_wav(&rendered, output)?;
    Ok(rendered.report())
}

/// `<source> tuned.wav` in `folder`, numbered when taken.
pub fn free_output(folder: &Path, source: &Path) -> Option<PathBuf> {
    let stem = source.file_stem()?.to_string_lossy();
    // Rendering a render again keeps one suffix.
    let stem = stem
        .rfind(RENDER_SUFFIX)
        .filter(|at| {
            stem[at + RENDER_SUFFIX.len()..]
                .chars()
                .all(|c| c == ' ' || c.is_ascii_digit())
        })
        .map_or(&*stem, |at| &stem[..at]);
    (1..=MAX_NAME_TRIES)
        .map(|number| match number {
            1 => format!("{stem}{RENDER_SUFFIX}.{SAVE_EXTENSION}"),
            _ => format!("{stem}{RENDER_SUFFIX} {number}.{SAVE_EXTENSION}"),
        })
        .map(|name| folder.join(name))
        .find(|path| !path.exists())
}
