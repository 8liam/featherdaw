//! Offline audio file edits, shared by the headless session and the app.

use std::path::PathBuf;

use studio_media::edit::{
    AudioDoc, EditOp, EditReport, FrameRange, IsolatePart, apply_op, check_output, load_audio,
    save_wav,
};

use super::types::{AudioEditOpSpec, AudioEditSpec, FrameRangeSpec, IsolatePartSpec};
use crate::command::Command;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// A written file, and the command that places it when the spec asks.
#[derive(Debug, Clone)]
pub struct AudioEdit {
    /// File written.
    pub path: PathBuf,
    /// What it holds.
    pub report: EditReport,
    /// Whether the file is new, so a failed placement may remove it.
    pub created: bool,
    /// Places the file in the playlist; apply it after writing.
    pub place: Option<Command>,
}

/// Decodes the source, applies the ops and writes the output. Nothing is
/// written when a check or an op fails.
pub fn edit_audio_file(spec: &AudioEditSpec) -> Result<AudioEdit, ControlError> {
    if !spec.source.is_absolute() {
        return Err(Invalid::SamplePath(spec.source.clone()).into());
    }
    check_output(Some(&spec.source), &spec.output, spec.overwrite)?;
    let mut doc = load_audio(&spec.source)?;
    let mut clipboard = None;
    for op in &spec.ops {
        let op = to_op(&doc, *op);
        apply_op(&mut doc, &mut clipboard, &op)?;
    }
    let created = !spec.output.exists();
    save_wav(&doc, &spec.output)?;
    let place = spec.place.map(|place| Command::PlaceAudioClip {
        track: place.track,
        sample: spec.output.clone(),
        start: place.start,
        length: None,
        mixer_track: place.mixer_track,
    });
    Ok(AudioEdit {
        path: spec.output.clone(),
        report: doc.report(),
        created,
        place,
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

    /// Removes the written file after a failed placement, unless it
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
fn to_op(doc: &AudioDoc, spec: AudioEditOpSpec) -> EditOp {
    match spec {
        AudioEditOpSpec::Cut { range: r } => EditOp::Cut { range: range(r) },
        AudioEditOpSpec::Copy { range: r } => EditOp::Copy { range: range(r) },
        AudioEditOpSpec::Paste { at } => EditOp::Paste { at },
        AudioEditOpSpec::Delete { range: r } => EditOp::Delete { range: range(r) },
        AudioEditOpSpec::Trim { range: r } => EditOp::Trim { range: range(r) },
        AudioEditOpSpec::Silence { range: r } => EditOp::Silence {
            range: or_all(doc, r),
        },
        AudioEditOpSpec::Normalize { range: r, peak_db } => EditOp::Normalize {
            range: or_all(doc, r),
            peak_db,
        },
        AudioEditOpSpec::Reverse { range: r } => EditOp::Reverse {
            range: or_all(doc, r),
        },
        AudioEditOpSpec::FadeIn { range: r } => EditOp::FadeIn { range: range(r) },
        AudioEditOpSpec::FadeOut { range: r } => EditOp::FadeOut { range: range(r) },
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
    }
}
