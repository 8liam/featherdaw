//! Render, stem and consolidate requests turned into settings.

use std::path::{Path, PathBuf};

use super::types::{BouncePatternSpec, ConsolidateSpec, RenderSpec, StemSpec};
use crate::config::CONSOLIDATE_DIR;
use crate::error::{ControlError, Invalid};
use crate::model::{AudioFormatSpec, BitDepthSpec, RangeSpec, TailSpec};
use crate::render::{RenderOptions, RenderSettings, StemSettings, format_of_path};

/// Options with the request's choices over the defaults.
fn options(
    sample_rate: u32,
    format: AudioFormatSpec,
    bit_depth: Option<BitDepthSpec>,
    tail: Option<TailSpec>,
    range: Option<RangeSpec>,
    mp3_kbps: Option<u32>,
    ogg_quality: Option<i8>,
) -> RenderOptions {
    let defaults = RenderOptions::new(sample_rate);
    RenderOptions {
        format,
        bit_depth: bit_depth.unwrap_or(defaults.bit_depth),
        tail: tail.unwrap_or(defaults.tail),
        range: range.unwrap_or(defaults.range),
        mp3_kbps: mp3_kbps.unwrap_or(defaults.mp3_kbps),
        ogg_quality: ogg_quality.unwrap_or(defaults.ogg_quality),
        ..defaults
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
        Ok(RenderSettings {
            path: self.path.clone(),
            options: options(
                self.sample_rate.unwrap_or(default_rate),
                format,
                self.bit_depth,
                self.tail,
                self.range,
                self.mp3_kbps,
                self.ogg_quality,
            ),
        })
    }
}

impl StemSpec {
    /// Settings, with file names starting with `project_name` when the
    /// request gives no name.
    pub fn settings(&self, project_name: &str, default_rate: u32) -> StemSettings {
        StemSettings {
            dir: self.dir.clone(),
            name: self.name.clone().unwrap_or_else(|| project_name.to_owned()),
            options: options(
                self.sample_rate.unwrap_or(default_rate),
                self.format.unwrap_or_default(),
                self.bit_depth,
                self.tail,
                self.range,
                self.mp3_kbps,
                self.ogg_quality,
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

fn render_dir(dir: Option<&PathBuf>, project_path: Option<&Path>) -> Result<PathBuf, ControlError> {
    if let Some(dir) = dir {
        return Ok(dir.clone());
    }
    project_path
        .and_then(Path::parent)
        .map(|parent| parent.join(CONSOLIDATE_DIR))
        .ok_or(ControlError::NoPath)
}
