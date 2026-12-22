//! Render, stem and consolidate requests turned into settings.

use std::path::{Path, PathBuf};

use super::types::{BouncePatternSpec, ConsolidateSpec, RenderSpec, ResampleSpec, StemSpec};
use crate::config::CONSOLIDATE_DIR;
use crate::error::{ControlError, Invalid};
use studio_core::PatternId;
use studio_engine::LevelMode;

use crate::model::{AudioFormatSpec, BitDepthSpec, LevelSpec, RangeSpec, TailSpec};
use crate::render::{RenderOptions, RenderSettings, StemSettings, format_of_path};

/// The choices a render and a stem request share, each `None` for the
/// default.
struct Choices {
    bit_depth: Option<BitDepthSpec>,
    tail: Option<TailSpec>,
    range: Option<RangeSpec>,
    mp3_kbps: Option<u32>,
    ogg_quality: Option<i8>,
    dither: Option<bool>,
    level: Option<LevelSpec>,
    pattern: Option<PatternId>,
}

impl Choices {
    /// Options with these choices over the defaults.
    fn options(self, sample_rate: u32, format: AudioFormatSpec) -> RenderOptions {
        let defaults = RenderOptions::new(sample_rate);
        RenderOptions {
            format,
            bit_depth: self.bit_depth.unwrap_or(defaults.bit_depth),
            tail: self.tail.unwrap_or(defaults.tail),
            range: self.range.unwrap_or(defaults.range),
            mp3_kbps: self.mp3_kbps.unwrap_or(defaults.mp3_kbps),
            ogg_quality: self.ogg_quality.unwrap_or(defaults.ogg_quality),
            dither: self.dither.unwrap_or(defaults.dither),
            level: self.level.map_or(defaults.level, LevelMode::from),
            pattern: self.pattern,
            ..defaults
        }
    }
}

impl RenderSpec {
    /// Settings, with the format taken from the path when none is given.
    pub fn settings(&self, default_rate: u32) -> Result<RenderSettings, Invalid> {
        let format = match self.format {
            Some(format) => format,
            None => format_of_path(&self.path)
                .ok_or_else(|| Invalid::UnknownFormat(self.path.clone()))?,
        };
        let choices = Choices {
            bit_depth: self.bit_depth,
            tail: self.tail,
            range: self.range,
            mp3_kbps: self.mp3_kbps,
            ogg_quality: self.ogg_quality,
            dither: self.dither,
            level: self.level,
            pattern: self.pattern,
        };
        Ok(RenderSettings {
            path: self.path.clone(),
            options: choices.options(self.sample_rate.unwrap_or(default_rate), format),
        })
    }
}

impl StemSpec {
    /// Settings, with file names starting with `project_name` when the
    /// request gives no name.
    pub fn settings(&self, project_name: &str, default_rate: u32) -> StemSettings {
        let choices = Choices {
            bit_depth: self.bit_depth,
            tail: self.tail,
            range: self.range,
            mp3_kbps: self.mp3_kbps,
            ogg_quality: self.ogg_quality,
            dither: self.dither,
            level: self.level,
            pattern: self.pattern,
        };
        StemSettings {
            dir: self.dir.clone(),
            name: self.name.clone().unwrap_or_else(|| project_name.to_owned()),
            options: choices.options(
                self.sample_rate.unwrap_or(default_rate),
                self.format.unwrap_or_default(),
            ),
        }
    }
}

impl ConsolidateSpec {
    /// Folder for the audio: the request's, or `Rendered` next to the
    /// project file.
    pub fn dir(&self, project_path: Option<&Path>) -> Result<PathBuf, ControlError> {
        render_dir(self.dir.as_ref(), project_path)
    }
}

impl BouncePatternSpec {
    /// Folder for the audio: the request's, or `Rendered` next to the
    /// project file.
    pub fn dir(&self, project_path: Option<&Path>) -> Result<PathBuf, ControlError> {
        render_dir(self.dir.as_ref(), project_path)
    }
}

impl ResampleSpec {
    /// Folder for the audio: the request's, or `Rendered` next to the
    /// project file.
    pub fn dir(&self, project_path: Option<&Path>) -> Result<PathBuf, ControlError> {
        render_dir(self.dir.as_ref(), project_path)
    }

    /// The tail asked for, or none, so the audio fills the range exactly.
    pub fn tail(&self) -> TailSpec {
        self.tail.unwrap_or(TailSpec::Cut)
    }
}

pub(super) fn render_dir(
    dir: Option<&PathBuf>,
    project_path: Option<&Path>,
) -> Result<PathBuf, ControlError> {
    if let Some(dir) = dir {
        return Ok(dir.clone());
    }
    project_path
        .and_then(Path::parent)
        .map(|parent| parent.join(CONSOLIDATE_DIR))
        .ok_or(ControlError::NoRenderDir)
}
