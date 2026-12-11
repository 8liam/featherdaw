//! Sample pool lookups and audio clip lengths.

use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{Edit, Project, SampleId, SampleRef, Tick};
use studio_library::config::AUDIO_EXTENSIONS;
use studio_plugin::builtin::ATLAS_PATCH_EXTENSIONS;

use super::config::{LAST_FRAME_OFFSET, MIN_CLIP_TICKS};
use super::types::AudioProbes;
use crate::command::Command;
use crate::error::{ControlError, Invalid};

/// Checks that `path` is an absolute path to an existing audio file.
pub(crate) fn check_sample_path(path: &Path) -> Result<(), Invalid> {
    let audio = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            AUDIO_EXTENSIONS
                .iter()
                .any(|(names, _)| names.iter().any(|name| name.eq_ignore_ascii_case(ext)))
        });
    if path.is_absolute() && audio && path.is_file() {
        Ok(())
    } else {
        Err(Invalid::SamplePath(path.to_path_buf()))
    }
}

/// Checks that `path` is an absolute path to an existing `.sfz` or `.sf2` file.
pub(crate) fn check_patch_path(path: &Path) -> Result<(), Invalid> {
    let patch = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ATLAS_PATCH_EXTENSIONS
                .iter()
                .any(|name| name.eq_ignore_ascii_case(ext))
        });
    if path.is_absolute() && patch && path.is_file() {
        Ok(())
    } else {
        Err(Invalid::PatchPath(path.to_path_buf()))
    }
}

/// The pool id of `path`, adding an `AddSample` edit when the pool has none.
pub(super) fn sample_for(
    project: &mut Project,
    path: &Path,
    edits: &mut Vec<Edit>,
) -> Result<SampleId, ControlError> {
    check_sample_path(path)?;
    if let Some(existing) = project.samples.iter().find(|sample| sample.path == path) {
        return Ok(existing.id);
    }
    let id = project.allocate_sample_id();
    edits.push(Edit::AddSample {
        sample: SampleRef {
            id,
            path: path.to_path_buf(),
            relative_path: None,
        },
    });
    Ok(id)
}

/// Reads the audio files that `commands` place without a length, so the
/// app can do the file IO off its main thread. Files that fail the path
/// check or the probe are left out; applying then reports the error.
pub fn probe_audio_clips(commands: &[Command]) -> AudioProbes {
    let mut probes = AudioProbes::new();
    for command in commands {
        if let Command::PlaceAudioClip {
            sample,
            length: None,
            ..
        } = command
            && !probes.contains_key(sample)
            && check_sample_path(sample).is_ok()
            && let Ok(info) = studio_media::probe_info(sample)
        {
            probes.insert(sample.clone(), info);
        }
    }
    probes
}

/// Length of a whole audio file in ticks at the project tempo. Same rule as
/// the app's audio clips: every frame is covered, at least one tick. Uses
/// the file's entry in `probes` when there is one.
pub(super) fn audio_length(
    project: &Project,
    path: &Path,
    probes: &AudioProbes,
) -> Result<Tick, ControlError> {
    let info = match probes.get(path) {
        Some(info) => info.clone(),
        None => studio_media::probe_info(path)?,
    };
    let frames = (info.duration_secs * f64::from(info.sample_rate)).round();
    let scale = frames_per_tick(info.sample_rate, project.tempo);
    let ticks = ((frames - LAST_FRAME_OFFSET) / scale).ceil();
    // Saturating float to integer cast; non-finite or negative becomes the minimum.
    let ticks = if ticks.is_finite() && ticks > 0.0 {
        ticks as u64
    } else {
        0
    };
    Ok(Tick(ticks.max(MIN_CLIP_TICKS)))
}
