//! Note edits of the pitch editor, saved for each audio clip so a tuned clip
//! stays editable after its render.

use serde::{Deserialize, Serialize};

use super::{ClipSource, Project, SampleRef};
use crate::config::PITCH_TRANSITION_MS_DEFAULT;
use crate::edit::Scale;
use crate::ids::{ClipId, SampleId};
use crate::project::ChannelKind;

/// One sung note and the edits made to it. Positions are audio frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PitchNote {
    /// First frame in the source.
    pub start: usize,
    /// Frame after the last in the source.
    pub end: usize,
    /// Detected pitch centre in MIDI keys.
    pub center: f32,
    /// First frame in the result.
    pub out_start: usize,
    /// Frame after the last in the result.
    pub out_end: usize,
    /// Semitones the note was moved by hand.
    pub shift: f32,
    /// Share of the way to the nearest scale note the centre is pulled, 0
    /// to 1. `None` follows `PitchSettings::correction`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction: Option<f32>,
    /// Slow pitch movement kept: 0 none, 1 as sung, up to 2.
    pub drift: f32,
    /// Fast pitch movement kept: 0 none, 1 as sung, up to 2.
    pub vibrato: f32,
    /// Formant shift in semitones; 0 keeps the voice's size.
    pub formant: f32,
    /// Level change in dB.
    pub gain_db: f32,
}

impl PitchNote {
    /// A note as it was sung.
    pub fn unedited(start: usize, end: usize, center: f32) -> Self {
        Self {
            start,
            end,
            center,
            out_start: start,
            out_end: end,
            shift: 0.0,
            correction: None,
            drift: 1.0,
            vibrato: 1.0,
            formant: 0.0,
            gain_db: 0.0,
        }
    }
}

/// Pitch editor settings of a whole file.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchSettings {
    /// Notes the correction pulls to.
    pub scale: Scale,
    /// Correction of notes without their own, 0 to 1.
    pub correction: f32,
    /// Glide between touching notes, in milliseconds.
    pub transition_ms: f32,
}

impl Default for PitchSettings {
    fn default() -> Self {
        Self {
            scale: Scale::default(),
            correction: 0.0,
            transition_ms: PITCH_TRANSITION_MS_DEFAULT,
        }
    }
}

/// The notes of one file with their edits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PitchSheet {
    /// Length of the file the notes were heard in. A file with another
    /// length was replaced, and the notes no longer fit it.
    pub frames: usize,
    /// Settings of the whole file.
    pub settings: PitchSettings,
    /// Notes in time order.
    pub notes: Vec<PitchNote>,
}

/// The saved note edits of one audio clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PitchEdit {
    /// The clip.
    pub clip: ClipId,
    /// The recording the notes were heard in.
    pub source: SampleId,
    /// What the clip played when this was saved: `source`, or a render of
    /// it. The edits count only while the clip still plays that file.
    pub played: SampleId,
    /// The notes.
    pub sheet: PitchSheet,
}

impl Project {
    /// The sample an audio clip plays. `None` for other clips.
    pub fn clip_sample(&self, clip: ClipId) -> Option<SampleId> {
        let ClipSource::Audio { channel, .. } = self.clip(clip)?.source else {
            return None;
        };
        match self.channel(channel)?.kind {
            ChannelKind::AudioClip { sample } => Some(sample),
            _ => None,
        }
    }

    /// The saved note edits behind what `clip` plays now, and the recording
    /// they belong to. A copy of a rendered clip finds the edits of the
    /// clip it was copied from.
    pub fn pitch_edit(&self, clip: ClipId) -> Option<(&PitchEdit, &SampleRef)> {
        let played = self.clip_sample(clip)?;
        let fits = |edit: &&PitchEdit| edit.played == played;
        let own = self.pitch_edits.iter().find(|edit| edit.clip == clip);
        let edit = own.filter(fits).or_else(|| {
            let mut all = self.pitch_edits.iter().filter(fits);
            all.find(|edit| edit.source != played)
        })?;
        Some((edit, self.sample(edit.source)?))
    }
}
