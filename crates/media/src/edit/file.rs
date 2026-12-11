//! Loading and saving edited audio.

use std::path::{Path, PathBuf};

use super::config::{SAVE_BITS, SAVE_EXTENSION, SAVE_TEMP_EXTENSION};
use super::error::AudioEditError;
use super::ops::apply_op;
use super::types::{AudioDoc, EditOp, EditReport};
use crate::{decode_file, probe_info};

/// Decodes `path` at its own sample rate, so a save keeps the rate.
pub fn load_audio(path: &Path) -> Result<AudioDoc, AudioEditError> {
    let info = probe_info(path)?;
    let buffer = decode_file(path, info.sample_rate)?;
    Ok(AudioDoc::from_buffer(&buffer))
}

/// Checks that `output` is an absolute `.wav` path and, unless
/// `overwrite`, not the `source` file itself (compared after resolving
/// links and `..`).
pub fn check_output(
    source: Option<&Path>,
    output: &Path,
    overwrite: bool,
) -> Result<(), AudioEditError> {
    let wav = output
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SAVE_EXTENSION));
    if !output.is_absolute() || !wav {
        return Err(AudioEditError::OutputPath(output.to_path_buf()));
    }
    if overwrite {
        return Ok(());
    }
    match source {
        Some(source) if resolve(source) == resolve(output) => {
            Err(AudioEditError::OverwriteSource(output.to_path_buf()))
        }
        _ => Ok(()),
    }
}

/// `path` with links and `..` resolved as far as the file system allows;
/// a missing file resolves through its folder.
fn resolve(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => parent
            .canonicalize()
            .map_or_else(|_| path.to_path_buf(), |parent| parent.join(name)),
        _ => path.to_path_buf(),
    }
}

/// Writes `doc` to `path` as a 32-bit float WAV file. The file is written
/// beside the target first and renamed over it, so a failed write leaves an
/// existing file whole.
pub fn save_wav(doc: &AudioDoc, path: &Path) -> Result<(), AudioEditError> {
    let spec = hound::WavSpec {
        channels: doc.channels(),
        sample_rate: doc.sample_rate,
        bits_per_sample: SAVE_BITS,
        sample_format: hound::SampleFormat::Float,
    };
    let partial = path.with_extension(SAVE_TEMP_EXTENSION);
    let written = (|| {
        let mut writer = hound::WavWriter::create(&partial, spec)?;
        for frame in 0..doc.frames() {
            for plane in &doc.planes {
                writer.write_sample(plane.get(frame).copied().unwrap_or(0.0))?;
            }
        }
        writer.finalize()
    })();
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(error.into());
    }
    std::fs::rename(&partial, path).map_err(|error| {
        let _ = std::fs::remove_file(&partial);
        AudioEditError::Media(error.into())
    })
}

/// Decodes `source`, applies `ops` in order (cut and copy feed later
/// pastes) and writes the result to `output`. Replacing `source` needs
/// `overwrite`. Nothing is written when an op fails.
pub fn edit_file(
    source: &Path,
    output: &Path,
    ops: &[EditOp],
    overwrite: bool,
) -> Result<EditReport, AudioEditError> {
    check_output(Some(source), output, overwrite)?;
    let mut doc = load_audio(source)?;
    let mut clipboard = None;
    for op in ops {
        apply_op(&mut doc, &mut clipboard, op)?;
    }
    save_wav(&doc, output)?;
    Ok(doc.report())
}
