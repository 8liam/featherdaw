//! Loudness and peak per song section, for the master and every mixer
//! track. Built from `pattern_stats` (section bounds in seconds) and
//! `render_stems` (one file per track) or `render_wav` for the master
//! alone, so it works the same live and headless.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use studio_analysis::features::{integrated_loudness_channels, peak_dbfs};
use studio_control::{
    AudioFormatSpec, BitDepthSpec, ChannelSource, PatternStatsView, Query, RangeSpec, RenderSpec,
    RequestPayload, Response, SectionStats, SessionCommand, Snapshot, StemSpec, TailSpec,
};
use studio_core::{ChannelId, MixerTrackIndex, SampleBuffer};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{RENDER_EXTENSION, RENDER_REPORT_DIR_PREFIX, RENDER_REPORT_STEM_NAME};
use crate::error::ToolError;

/// Arguments of `render_report`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderReportArgs {
    /// Frames per second of the renders, at least 8000; defaults to 48000.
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
    /// Whether a channel that feeds this track, directly or through routing
    /// and sends, has notes or audio clips in the section. When not, its
    /// loudness is null whatever the file holds (master effect noise, tails).
    playing: bool,
    #[serde(flatten)]
    level: Level,
}

/// Mixer tracks that carry sound in `section`: the inserts of the channels
/// with hits or audio clips there (a layer's children too), and every track
/// those route or send audio to. Master always plays.
fn playing_tracks(section: &SectionStats, snapshot: &Snapshot) -> Vec<MixerTrackIndex> {
    let mut channels: Vec<ChannelId> = section
        .elements
        .iter()
        .map(|element| element.channel)
        .collect();
    channels.extend(
        snapshot
            .channels
            .iter()
            .filter(|channel| matches!(channel.source, ChannelSource::AudioClip { .. }))
            .filter(|channel| section.audio.contains(&channel.name))
            .map(|channel| channel.id),
    );
    let mut index = 0;
    while let Some(id) = channels.get(index).copied() {
        index += 1;
        let Some(channel) = snapshot.channels.iter().find(|channel| channel.id == id) else {
            continue;
        };
        if let ChannelSource::Layer { children } = &channel.source {
            for child in children {
                if !channels.contains(child) {
                    channels.push(*child);
                }
            }
        }
    }
    let mut tracks = vec![MixerTrackIndex::MASTER];
    tracks.extend(
        snapshot
            .channels
            .iter()
            .filter(|channel| channels.contains(&channel.id))
            .map(|channel| channel.mixer_track),
    );
    let mut index = 0;
    while let Some(track) = tracks.get(index).copied() {
        index += 1;
        let Some(strip) = snapshot.mixer.iter().find(|strip| strip.index == track) else {
            continue;
        };
        let outputs = std::iter::once(strip.route_to).chain(
            strip
                .sends
                .iter()
                .map(|(to, _)| *to)
                .filter(|to| !strip.sidechain_sends.contains(to)),
        );
        for to in outputs {
            if !tracks.contains(&to) {
                tracks.push(to);
            }
        }
    }
    tracks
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
        Level {
            peak_dbfs: peak,
            loudness_lufs: integrated_loudness_channels(&channels, buffer.sample_rate),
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

fn snapshot(studio: &mut Studio) -> Result<Snapshot, ToolError> {
    match studio.request(RequestPayload::Query(Query::Snapshot))? {
        Response::Snapshot(snapshot) => Ok(snapshot),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

fn decode(path: &Path, sample_rate: u32) -> Result<SampleBuffer, ToolError> {
    studio_media::decode_file(path, sample_rate)
        .map_err(|error| ToolError::Unexpected(format!("{}: {error}", path.display())))
}

fn render_report(studio: &mut Studio, args: RenderReportArgs) -> ToolResult {
    let sections = sections(studio)?;
    let project = snapshot(studio)?;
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
    if !args.tracks.unwrap_or(true) {
        let (master, skipped) = master_file(studio, dir.path(), args.sample_rate)?;
        return report(&master, &[], sections, &project, &skipped);
    }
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
        dither: None,
        level: None,
        pattern: None,
    };
    let payload = RequestPayload::Session(SessionCommand::RenderStems(spec));
    let stems = match studio.request(payload)? {
        Response::StemsRendered(report) => report,
        other => return Err(ToolError::Unexpected(format!("{other:?}"))),
    };
    let files = stems
        .stems
        .iter()
        .map(|stem| {
            Ok(Decoded {
                track: stem.track.0,
                name: stem.name.clone(),
                buffer: decode(&stem.path, stems.sample_rate)?,
            })
        })
        .collect::<Result<Vec<_>, ToolError>>()?;
    let (masters, tracks): (Vec<Decoded>, Vec<Decoded>) =
        files.into_iter().partition(|file| file.track == 0);
    let master = masters
        .first()
        .ok_or_else(|| ToolError::Unexpected("render_stems wrote no master file".into()))?;
    report(master, &tracks, sections, &project, &stems.skipped_samples)
}

/// Renders the master alone, which costs one pass instead of one per track.
fn master_file(
    studio: &mut Studio,
    dir: &Path,
    sample_rate: Option<u32>,
) -> Result<(Decoded, Vec<PathBuf>), ToolError> {
    let spec = RenderSpec {
        path: dir
            .join(RENDER_REPORT_STEM_NAME)
            .with_extension(RENDER_EXTENSION),
        sample_rate,
        format: Some(AudioFormatSpec::Wav),
        bit_depth: Some(BitDepthSpec::Float32),
        tail: Some(TailSpec::Cut),
        range: Some(RangeSpec::Song),
        mp3_kbps: None,
        ogg_quality: None,
        dither: None,
        level: None,
        pattern: None,
    };
    match studio.request(RequestPayload::Session(SessionCommand::Render(spec)))? {
        Response::Rendered(file) => Ok((
            Decoded {
                track: MixerTrackIndex::MASTER.0,
                name: String::new(),
                buffer: decode(&file.path, file.sample_rate)?,
            },
            file.skipped_samples,
        )),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// Measures the rendered files over every section.
fn report(
    master: &Decoded,
    tracks: &[Decoded],
    sections: Vec<SectionStats>,
    project: &Snapshot,
    skipped_samples: &[PathBuf],
) -> ToolResult {
    let measured: Vec<SectionLevel> = sections
        .into_iter()
        .map(|section| {
            let playing = playing_tracks(&section, project);
            SectionLevel {
                master: master.level(section.start_secs, section.end_secs),
                tracks: tracks
                    .iter()
                    .map(|file| {
                        let on = playing.contains(&MixerTrackIndex(file.track));
                        let mut level = file.level(section.start_secs, section.end_secs);
                        if !on {
                            level.loudness_lufs = None;
                        }
                        TrackLevel {
                            track: file.track,
                            name: file.name.clone(),
                            playing: on,
                            level,
                        }
                    })
                    .collect(),
                name: section.name,
                start: section.start.0,
                end: section.end.0,
                start_secs: section.start_secs,
                end_secs: section.end_secs,
            }
        })
        .collect();
    Ok(json!({
        "sample_rate": master.buffer.sample_rate,
        "whole_song": master.level(0.0, f64::INFINITY),
        "sections": measured,
        "skipped_samples": skipped_samples,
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
         the master only. Loudness is null for a stretch under 400 ms or a silent one, and for \
         a track with playing: false (nothing feeding it has notes or clips in the section).",
        Effect::Read,
        render_report,
    );
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

    use studio_control::{
        ChannelSetting, Command, MixerSetting, NoteSpec, PatternClipSpec, WriteMode, apply, query,
    };
    use studio_core::Project;

    use super::*;

    fn run(project: &mut Project, command: Command) {
        apply(project, command).unwrap();
    }

    /// Channel 0 plays through insert 1, which routes to 3 and sidechains
    /// 4; channel 1 sits silent on insert 2.
    #[test]
    fn only_tracks_fed_by_playing_channels_play() {
        let mut project = Project::new_default();
        let (on, off) = (project.channels[0].id, project.channels[1].id);
        let track = |index| MixerTrackIndex(index);
        for (channel, insert) in [(on, 1), (off, 2)] {
            run(
                &mut project,
                Command::SetChannel {
                    channel,
                    setting: ChannelSetting::MixerTrack(track(insert)),
                },
            );
        }
        run(
            &mut project,
            Command::SetMixerTrack {
                track: track(1),
                setting: MixerSetting::RouteTo(track(3)),
            },
        );
        run(
            &mut project,
            Command::SetMixerSend {
                track: track(1),
                to: track(4),
                level: 1.0,
                sidechain: Some(true),
            },
        );
        let pattern = project.patterns[0].id;
        run(
            &mut project,
            Command::WriteNotes {
                pattern,
                channel: on,
                notes: vec![NoteSpec {
                    start: studio_core::Tick(0),
                    length: studio_core::Tick(24),
                    key: 60,
                    ..Default::default()
                }],
                mode: WriteMode::ReplaceLane,
            },
        );
        let clip_track = project.playlist.tracks[0].id;
        run(
            &mut project,
            Command::PlacePatternClips {
                clips: vec![PatternClipSpec {
                    track: clip_track,
                    pattern,
                    start: studio_core::Tick(0),
                    length: None,
                }],
            },
        );
        let Response::PatternStats(stats) = query(
            &project,
            Query::PatternStats {
                pattern: None,
                drum_only: false,
            },
        )
        .unwrap() else {
            panic!("expected pattern stats");
        };
        let Response::Snapshot(snapshot) = query(&project, Query::Snapshot).unwrap() else {
            panic!("expected a snapshot");
        };
        let mut playing = playing_tracks(&stats.sections[0], &snapshot);
        playing.sort_unstable();
        assert_eq!(playing, [0, 1, 3].map(track));
    }
}
