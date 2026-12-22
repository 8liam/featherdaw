//! Offline audio file edits, shared by the headless session and the app.

use std::path::{Path, PathBuf};

use studio_core::{Project, target_sample};
use studio_media::edit::{
    AudioDoc, DEFAULT_NOISE_AMOUNT, EditMemory, EditOp, EditReport, FrameRange, IsolatePart,
    SAMPLES_DIR, apply_op, check_output, load_audio, save_wav, unused_output,
};

use super::types::{AudioEditOpSpec, AudioEditSpec, FrameRangeSpec, IsolatePartSpec};
use crate::command::Command;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// An edit with both files known, ready to run away from the project.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioEditJob {
    source: PathBuf,
    output: PathBuf,
    ops: Vec<AudioEditOpSpec>,
    overwrite: bool,
    snap: bool,
    follow_up: Option<Command>,
}

impl AudioEditSpec {
    /// Finds the files the spec leaves out: the source is what `replace`
    /// plays now, and the output is a new file in the `Samples` folder
    /// beside the project file.
    pub fn resolve(
        self,
        project: &Project,
        project_path: Option<&Path>,
    ) -> Result<AudioEditJob, ControlError> {
        if self.place.is_some() && self.replace.is_some() {
            return Err(Invalid::PlaceAndReplace.into());
        }
        let source = match (self.source, self.replace) {
            (Some(source), _) => source,
            (None, Some(target)) => target_sample(project, target.into())?,
            (None, None) => return Err(Invalid::NoEditSource.into()),
        };
        let output = match (self.output, self.replace) {
            (Some(output), _) => output,
            (None, Some(_)) => {
                let folder = project_path
                    .and_then(Path::parent)
                    .ok_or(ControlError::NoPath)?;
                unused_output(&folder.join(SAMPLES_DIR), &source)?
            }
            (None, None) => return Err(Invalid::NoEditOutput.into()),
        };
        let placed = self.place.map(|place| Command::PlaceAudioClip {
            track: place.track,
            sample: output.clone(),
            start: place.start,
            length: None,
            mixer_track: place.mixer_track,
        });
        let replaced = self.replace.map(|target| Command::ReplaceSample {
            target,
            sample: output.clone(),
        });
        Ok(AudioEditJob {
            source,
            output,
            ops: self.ops,
            overwrite: self.overwrite,
            snap: self.snap,
            follow_up: placed.or(replaced),
        })
    }
}

/// A written file, and the command that puts it to use when the spec asks.
#[derive(Debug, Clone)]
pub struct AudioEdit {
    /// File written.
    pub path: PathBuf,
    /// What it holds.
    pub report: EditReport,
    /// Whether the file is new, so a failed placement may remove it.
    pub created: bool,
    /// Places the file in the playlist or points a clip or channel at it;
    /// apply it after writing.
    pub follow_up: Option<Command>,
}

/// Decodes the source, applies the ops and writes the output. Nothing is
/// written when a check or an op fails.
pub fn edit_audio_file(job: &AudioEditJob) -> Result<AudioEdit, ControlError> {
    if !job.source.is_absolute() {
        return Err(Invalid::SamplePath(job.source.clone()).into());
    }
    check_output(Some(&job.source), &job.output, job.overwrite)?;
    let mut doc = load_audio(&job.source)?;
    let mut memory = EditMemory::default();
    for op in &job.ops {
        let mut op = to_op(&doc, *op)?;
        if job.snap {
            op = op.snapped(&doc);
        }
        apply_op(&mut doc, &mut memory, &op)?;
    }
    if let Some(folder) = job.output.parent() {
        std::fs::create_dir_all(folder).map_err(studio_media::MediaError::from)?;
    }
    let created = !job.output.exists();
    save_wav(&doc, &job.output)?;
    Ok(AudioEdit {
        path: job.output.clone(),
        report: doc.report(),
        created,
        follow_up: job.follow_up.clone(),
    })
}

impl AudioEdit {
    /// The reply, with the clip from the placement's reply when there was one.
    pub fn response(&self, placed: Option<&Response>) -> Response {
        let clip = placed.and_then(Response::placed_clip);
        Response::AudioFileEdited {
            path: self.path.clone(),
            frames: self.report.frames,
            sample_rate: self.report.sample_rate,
            channels: self.report.channels,
            peak: self.report.peak,
            clip: clip.map(|(clip, _, _)| clip),
            channel: clip.map(|(_, channel, _)| channel),
            length: clip.map(|(_, _, length)| length),
        }
    }

    /// Removes the written file after a failed follow-up, unless it
    /// replaced a file that was there before.
    pub fn discard(&self) {
        if self.created {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn range(spec: FrameRangeSpec) -> FrameRange {
    FrameRange::new(spec.start, spec.end)
}

fn or_all(doc: &AudioDoc, spec: Option<FrameRangeSpec>) -> FrameRange {
    spec.map_or_else(|| doc.all(), range)
}

/// The media op for `spec`, with omitted ranges covering `doc` as it is now.
fn to_op(doc: &AudioDoc, spec: AudioEditOpSpec) -> Result<EditOp, Invalid> {
    Ok(match spec {
        AudioEditOpSpec::Cut { range: r } => EditOp::Cut { range: range(r) },
        AudioEditOpSpec::Copy { range: r } => EditOp::Copy { range: range(r) },
        AudioEditOpSpec::Paste { at } => EditOp::Paste { at },
        AudioEditOpSpec::Delete { range: r } => EditOp::Delete { range: range(r) },
        AudioEditOpSpec::Trim { range: r } => EditOp::Trim { range: range(r) },
        AudioEditOpSpec::Silence { range: r } => EditOp::Silence {
            range: or_all(doc, r),
        },
        AudioEditOpSpec::Normalize {
            range: r,
            peak_db,
            lufs,
        } => {
            let range = or_all(doc, r);
            match (peak_db, lufs) {
                (Some(_), Some(_)) => return Err(Invalid::NormalizeTargets),
                (None, Some(lufs)) => EditOp::NormalizeLoudness { range, lufs },
                (peak_db, None) => EditOp::Normalize { range, peak_db },
            }
        }
        AudioEditOpSpec::RemoveDc { range: r } => EditOp::RemoveDc {
            range: or_all(doc, r),
        },
        AudioEditOpSpec::CrossfadeLoop { range: r, fade } => EditOp::CrossfadeLoop {
            range: or_all(doc, r),
            fade,
        },
        AudioEditOpSpec::LearnNoise { range: r } => EditOp::LearnNoise { range: range(r) },
        AudioEditOpSpec::ReduceNoise { range: r, amount } => EditOp::ReduceNoise {
            range: or_all(doc, r),
            amount: amount.unwrap_or(DEFAULT_NOISE_AMOUNT),
        },
        AudioEditOpSpec::Reverse { range: r } => EditOp::Reverse {
            range: or_all(doc, r),
        },
        AudioEditOpSpec::FadeIn { range: r, curve } => EditOp::FadeIn {
            range: range(r),
            curve: curve.into(),
        },
        AudioEditOpSpec::FadeOut { range: r, curve } => EditOp::FadeOut {
            range: range(r),
            curve: curve.into(),
        },
        AudioEditOpSpec::Gain { range: r, db } => EditOp::Gain {
            range: or_all(doc, r),
            db,
        },
        AudioEditOpSpec::InsertSilence { at, frames } => EditOp::InsertSilence { at, frames },
        AudioEditOpSpec::Isolate { range: r, part } => EditOp::Isolate {
            range: or_all(doc, r),
            part: match part {
                IsolatePartSpec::Harmonic => IsolatePart::Harmonic,
                IsolatePartSpec::Percussive => IsolatePart::Percussive,
                IsolatePartSpec::Mid => IsolatePart::Mid,
                IsolatePartSpec::Side => IsolatePart::Side,
            },
        },
    })
}
