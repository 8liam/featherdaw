//! Render settings.

use std::path::PathBuf;

use studio_core::{ClipId, MixerTrackIndex, PatternId, PlaylistTrackId, Project};
use studio_engine::{ExportReport, LevelMode, RenderRange};

use crate::apply::{Applied, apply_batch};
use crate::command::Command;
use crate::config::{DEFAULT_DITHER, DEFAULT_MP3_KBPS, DEFAULT_OGG_QUALITY};
use crate::error::ControlError;
use crate::model::{AudioFormatSpec, BitDepthSpec, RangeSpec, TailSpec};
use crate::session::{ResampleModeSpec, ResampleSourceSpec};
use crate::view::{LoudnessReport, Response, StemReport};

/// How to render, apart from where.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// Frames per second of the file.
    pub sample_rate: u32,
    /// File format.
    pub format: AudioFormatSpec,
    /// Sample format of WAV and FLAC files.
    pub bit_depth: BitDepthSpec,
    /// What happens to the sound past the end.
    pub tail: TailSpec,
    /// Stretch of the song to render.
    pub range: RangeSpec,
    /// MP3 bitrate in kbps.
    pub mp3_kbps: u32,
    /// Ogg Vorbis quality, -1 to 10.
    pub ogg_quality: i8,
    /// TPDF dither when reducing to 16 or 24 bits (WAV and FLAC).
    pub dither: bool,
    /// Gain applied once the whole render is measured.
    pub level: LevelMode,
    /// Render only this pattern from its start (FL's pattern mode) instead
    /// of the playlist.
    pub pattern: Option<PatternId>,
}

impl RenderOptions {
    /// Dithered 16-bit WAV of the whole song at `sample_rate`, with a one
    /// second tail and the level left alone.
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            format: AudioFormatSpec::default(),
            bit_depth: BitDepthSpec::default(),
            tail: TailSpec::default(),
            range: RangeSpec::default(),
            mp3_kbps: DEFAULT_MP3_KBPS,
            ogg_quality: DEFAULT_OGG_QUALITY,
            dither: DEFAULT_DITHER,
            level: LevelMode::Off,
            pattern: None,
        }
    }
}

/// Where and how to render.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderSettings {
    /// File to write. Its extension must match `options.format`.
    pub path: PathBuf,
    /// Format, length and quality.
    pub options: RenderOptions,
}

/// Where and how to render one file per mixer track plus the master.
#[derive(Debug, Clone, PartialEq)]
pub struct StemSettings {
    /// Existing folder the files go into.
    pub dir: PathBuf,
    /// Start of every file name.
    pub name: String,
    /// Format, length and quality of every file.
    pub options: RenderOptions,
}

/// One file of a stem render, before it renders.
#[derive(Debug, Clone)]
pub struct StemJob {
    /// Mixer track; master for the full mix.
    pub track: MixerTrackIndex,
    /// Track name.
    pub name: String,
    /// File to write.
    pub path: PathBuf,
    /// Project copy with only this track soloed, or the project as it is
    /// for the master.
    pub project: Project,
}

impl StemJob {
    /// The report line for this file once `report` came back.
    pub fn report(&self, report: &ExportReport, sample_rate: u32) -> StemReport {
        StemReport {
            track: self.track,
            name: self.name.clone(),
            path: self.path.clone(),
            frames: report.frames,
            seconds: super::render::seconds(report.frames, sample_rate),
            peak: report.peak,
            loudness: LoudnessReport::from(report),
        }
    }
}

/// A consolidate worked out but not yet rendered or applied: the project
/// to render, the stretch, the file and the edits that swap the clips for
/// the rendered audio.
#[derive(Debug, Clone)]
pub struct Consolidation {
    /// Copy of the project with only the chosen clips (and automation) and
    /// a neutral master.
    pub project: Project,
    /// Stretch covered by the chosen clips.
    pub range: RenderRange,
    /// File to render into. Nothing exists there yet.
    pub path: PathBuf,
    /// Track of the earliest chosen clip, where the audio clip goes.
    pub track: PlaylistTrackId,
    /// Clips replaced by the audio clip; empty for a pattern bounce.
    pub clips: Vec<ClipId>,
    /// Name of the undo step.
    pub label: &'static str,
}

/// What a finished render measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rendered {
    /// Frames per channel.
    pub frames: u64,
    /// Largest absolute sample.
    pub peak: f32,
    /// Frames per second.
    pub sample_rate: u32,
}

/// A bounce to audio: a song copy to render, then a change to the project
/// that uses the file.
pub trait Bounce: Send + 'static {
    /// What to render, and into which file.
    fn song(&self) -> &Consolidation;

    /// Puts the rendered file to use as one undo step. On error the project
    /// is unchanged and the caller removes the file.
    fn apply(&self, project: &mut Project, rendered: Rendered) -> Result<Applied, ControlError>;
}

impl Bounce for Consolidation {
    fn song(&self) -> &Consolidation {
        self
    }

    fn apply(&self, project: &mut Project, _: Rendered) -> Result<Applied, ControlError> {
        let label = Some(self.label.to_owned());
        let applied = apply_batch(project, label, self.commands())?;
        Ok(Applied {
            response: self.response(applied.response),
            undo: applied.undo,
        })
    }
}

/// A resample worked out but not yet rendered.
#[derive(Debug, Clone)]
pub struct Resample {
    /// What to render. Its track and clips are not used.
    pub render: Consolidation,
    pub(super) mode: ResampleModeSpec,
    pub(super) source: ResampleSourceSpec,
    /// Playlist track asked for.
    pub(super) track: Option<PlaylistTrackId>,
}

impl Consolidation {
    /// The reply, built from the batch reply to `commands()`. Any other reply
    /// is passed through.
    fn response(&self, applied: Response) -> Response {
        match applied.placed_clip() {
            Some((clip, channel, length)) => Response::Consolidated {
                path: self.path.clone(),
                clip,
                channel,
                track: self.track,
                start: self.range.start,
                length,
                replaced: self.clips.clone(),
            },
            None => applied,
        }
    }

    /// Commands that delete the chosen clips, if any, and place the
    /// rendered file, to apply as one batch once the file exists.
    fn commands(&self) -> Vec<Command> {
        let delete = (!self.clips.is_empty()).then(|| Command::DeleteClips {
            clips: self.clips.clone(),
        });
        delete
            .into_iter()
            .chain([Command::PlaceAudioClip {
                track: self.track,
                sample: self.path.clone(),
                start: self.range.start,
                length: None,
                mixer_track: None,
            }])
            .collect()
    }
}
