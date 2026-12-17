//! Loudness and peak per song section, for the master and every mixer
//! track. Built from `pattern_stats` (section bounds in seconds) and
//! `render_stems` (one file per track), so it works the same live and
//! headless.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use studio_analysis::features::{integrated_loudness, peak_dbfs};
use studio_control::{
    AudioFormatSpec, BitDepthSpec, PatternStatsView, Query, RangeSpec, RequestPayload, Response,
    SectionStats, SessionCommand, StemSpec, TailSpec,
};
use studio_core::SampleBuffer;

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{RENDER_REPORT_DIR_PREFIX, RENDER_REPORT_STEM_NAME};
use crate::error::ToolError;

/// Arguments of `render_report`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderReportArgs {
    /// Frames per second of the renders; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Also render and measure every mixer track; defaults to true. Off
    /// renders the master only, which is faster.
    #[serde(default)]
    pub tracks: Option<bool>,
}

/// Peak and loudness of one stretch of one file.
#[derive(Debug, Clone, Copy, Serialize)]
struct Level {
    /// Sample peak in dBFS.
    peak_dbfs: f32,
    /// Integrated loudness in LUFS; null when the stretch is shorter than
    /// one 400 ms block or silent.
    loudness_lufs: Option<f32>,
}

#[derive(Debug, Serialize)]
struct TrackLevel {
    track: u16,
    name: String,
    #[serde(flatten)]
    level: Level,
}

#[derive(Debug, Serialize)]
struct SectionLevel {
    name: Option<String>,
    start: u64,
    end: u64,
    start_secs: f64,
    end_secs: f64,
    master: Level,
    tracks: Vec<TrackLevel>,
}

/// One rendered file, decoded.
struct Decoded {
    track: u16,
    name: String,
    buffer: SampleBuffer,
}

impl Decoded {
    /// Peak and loudness of the frames between two song times. BS.1770
    /// sums the power of the channels.
    fn level(&self, start_secs: f64, end_secs: f64) -> Level {
        let buffer = &self.buffer;
        let rate = f64::from(buffer.sample_rate);
        let frame = |secs: f64| ((secs * rate).max(0.0) as usize).min(buffer.frames);
        let (from, to) = (frame(start_secs), frame(end_secs));
        let channels: Vec<&[f32]> = (0..usize::from(buffer.channels))
            .filter_map(|channel| {
                let offset = channel * buffer.frames;
                buffer.data.get(offset + from..offset + to.max(from))
            })
            .collect();
        let peak = channels
            .iter()
            .map(|channel| peak_dbfs(channel))
            .fold(peak_dbfs(&[]), f32::max);
        let power: f32 = channels
            .iter()
            .filter_map(|channel| integrated_loudness(channel, buffer.sample_rate))
            .map(|lufs| 10.0_f32.powf(lufs / 10.0))
            .sum();
        Level {
            peak_dbfs: peak,
            loudness_lufs: (power > 0.0).then(|| 10.0 * power.log10()),
        }
    }
}

fn sections(studio: &mut Studio) -> Result<Vec<SectionStats>, ToolError> {
    let read = Query::PatternStats {
        pattern: None,
        drum_only: false,
    };
    match studio.request(RequestPayload::Query(read))? {
        Response::PatternStats(PatternStatsView { sections, .. }) => Ok(sections),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

fn decode(path: &Path, sample_rate: u32) -> Result<SampleBuffer, ToolError> {
    studio_media::decode_file(path, sample_rate)
        .map_err(|error| ToolError::Unexpected(format!("{}: {error}", path.display())))
}

fn render_report(studio: &mut Studio, args: RenderReportArgs) -> ToolResult {
    let sections = sections(studio)?;
    if sections.is_empty() {
        return Ok(json!({
            "sections": [],
            "note": "the playlist has no clips, so there is nothing to measure",
        }));
    }
    let dir = tempfile::Builder::new()
        .prefix(RENDER_REPORT_DIR_PREFIX)
        .tempdir()
        .map_err(|error| ToolError::Unexpected(error.to_string()))?;
    let spec = StemSpec {
        dir: dir.path().to_path_buf(),
        name: Some(RENDER_REPORT_STEM_NAME.to_owned()),
        sample_rate: args.sample_rate,
        format: Some(AudioFormatSpec::Wav),
        bit_depth: Some(BitDepthSpec::Float32),
        tail: Some(TailSpec::Cut),
        range: Some(RangeSpec::Song),
        mp3_kbps: None,
        ogg_quality: None,
    };
    let payload = RequestPayload::Session(SessionCommand::RenderStems(spec));
    let report = match studio.request(payload)? {
        Response::StemsRendered(report) => report,
        other => return Err(ToolError::Unexpected(format!("{other:?}"))),
    };
    let with_tracks = args.tracks.unwrap_or(true);
    let mut files = Vec::new();
    for stem in &report.stems {
        let master = stem.track.0 == 0;
        if master || with_tracks {
            files.push(Decoded {
                track: stem.track.0,
                name: stem.name.clone(),
                buffer: decode(&stem.path, report.sample_rate)?,
            });
        }
    }
    let (masters, tracks): (Vec<Decoded>, Vec<Decoded>) =
        files.into_iter().partition(|file| file.track == 0);
    let master = masters
        .first()
        .ok_or_else(|| ToolError::Unexpected("render_stems wrote no master file".into()))?;
    let measured: Vec<SectionLevel> = sections
        .into_iter()
        .map(|section| SectionLevel {
            master: master.level(section.start_secs, section.end_secs),
            tracks: tracks
                .iter()
                .map(|file| TrackLevel {
                    track: file.track,
                    name: file.name.clone(),
                    level: file.level(section.start_secs, section.end_secs),
                })
                .collect(),
            name: section.name,
            start: section.start.0,
            end: section.end.0,
            start_secs: section.start_secs,
            end_secs: section.end_secs,
        })
        .collect();
    Ok(json!({
        "sample_rate": report.sample_rate,
        "whole_song": master.level(0.0, f64::INFINITY),
        "sections": measured,
        "skipped_samples": report.skipped_samples,
    }))
}

/// Registers `render_report`.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<RenderReportArgs, _>(
        "render_report",
        "Render the song and report sample peak (dBFS) and integrated loudness (LUFS) per song \
         section, for the master and for every mixer track. Sections are the marker ranges \
         (plus the stretch before the first marker), or blocks of 8 bars when there are no \
         markers, the same sections pattern_stats reports. Use it to hear whether a drop is \
         louder than the verse, or which track dominates a section. Renders go to a temp \
         folder that is removed afterwards; the project is not changed. tracks: false measures \
         the master only. Loudness is null for a stretch under 400 ms or a silent one.",
        Effect::Read,
        render_report,
    );
}
