//! Sample pool lookups and audio clip lengths.

use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{Edit, Project, SampleId, SampleRef, Tick};
use studio_library::config::AUDIO_EXTENSIONS;

use super::config::{LAST_FRAME_OFFSET, MIN_CLIP_TICKS};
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

/// Length of a whole audio file in ticks at the project tempo. Same rule as
/// the app's audio clips: every frame is covered, at least one tick.
pub(super) fn audio_length(project: &Project, path: &Path) -> Result<Tick, ControlError> {
    let info = studio_media::probe_info(path)?;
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
