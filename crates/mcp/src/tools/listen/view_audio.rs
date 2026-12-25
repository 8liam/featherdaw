//! `view_audio`: waveform and spectrogram pictures.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_analysis::picture::{BarGrid, Panel, draw, encode_png};
use studio_control::{
    PatternStatsView, ProjectInfo, Query, RangeSpec, RenderSpec, RequestPayload, Response,
    SessionCommand, SongRenderer, TailSpec, isolate_track,
};
use studio_core::{MixerTrackIndex, Project, Tick};

use super::super::reference::check_audio_file;
use super::super::registry::{Effect, ToolRegistry, ToolResult};
use super::config::{LISTEN_RATE, PANELS_MAX, PICTURES_DIR};
use super::heard::Heard;
use crate::backend::Studio;
use crate::config::{IMAGES_KEY, PICTURE_EXTENSION, RENDER_EXTENSION, RENDER_REPORT_DIR_PREFIX};
use crate::error::ToolError;

/// Bars of the song.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BarsArg {
    /// First bar, from 1.
    pub first: u32,
    /// Number of bars.
    pub count: u32,
}

/// A file to draw.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FileArg {
    /// Absolute path of an audio file; it may lie outside the library.
    pub path: PathBuf,
    /// Left edge in seconds; defaults to the start of the file.
    #[serde(default)]
    pub start_secs: f64,
    /// Right edge in seconds; defaults to the end of the file.
    #[serde(default)]
    pub end_secs: Option<f64>,
}

/// Arguments of `view_audio`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ViewArgs {
    /// Files to draw below the project, or alone when `project` is false.
    #[serde(default)]
    pub files: Vec<FileArg>,
    /// Draw the project; defaults to true without files and false with them.
    #[serde(default)]
    pub project: Option<bool>,
    /// Bars of the project to draw; defaults to the whole song. Two to four
    /// bars show single hits.
    #[serde(default)]
    pub bars: Option<BarsArg>,
    /// Mixer tracks to draw alone, one panel each, instead of the full mix.
    #[serde(default)]
    pub tracks: Vec<u16>,
    /// Absolute .png path to write; defaults to a file in the cache folder
    /// that the next call replaces.
    #[serde(default)]
    pub output: Option<PathBuf>,
}

/// One panel before drawing.
struct Shot {
    title: String,
    mono: Vec<f32>,
    start_secs: f64,
    bars: Option<BarGrid>,
    sections: Vec<(f64, String)>,
}

/// Writes the panels as one picture and returns the result with the key the
/// server attaches images from.
fn write(shots: &[Shot], output: Option<PathBuf>, name: &str) -> ToolResult {
    let panels: Vec<Panel<'_>> = shots
        .iter()
        .map(|shot| Panel {
            title: shot.title.clone(),
            samples: &shot.mono,
            sample_rate: LISTEN_RATE,
            start_secs: shot.start_secs,
            bars: shot.bars,
            sections: shot.sections.clone(),
        })
        .collect();
    let png = encode_png(&draw(&panels)?)?;
    let path = match output {
        Some(path) => {
            crate::paths::check_output(&path, PICTURE_EXTENSION)?;
            path
        }
        None => {
            let dir = studio_utils::paths::cache_dir()
                .map_err(studio_library::LibraryError::from)?
                .join(PICTURES_DIR);
            std::fs::create_dir_all(&dir)?;
            dir.join(name).with_extension(PICTURE_EXTENSION)
        }
    };
    std::fs::write(&path, png)?;
    Ok(json!({
        IMAGES_KEY: [path],
        "panels": shots.iter().map(|shot| shot.title.clone()).collect::<Vec<_>>(),
    }))
}

/// Draws several sounds below each other, for `audition_sounds`.
pub(super) fn contact_sheet(sounds: &[(String, Heard)], name: &str) -> ToolResult {
    let shots: Vec<Shot> = sounds
        .iter()
        .take(PANELS_MAX)
        .map(|(title, heard)| Shot {
            title: title.clone(),
            mono: heard.mono(),
            start_secs: 0.0,
            bars: None,
            sections: Vec::new(),
        })
        .collect();
    write(&shots, None, name)
}

pub(super) fn info(studio: &mut Studio) -> Result<ProjectInfo, ToolError> {
    match studio.request(RequestPayload::Query(Query::Info))? {
        Response::Info(info) => Ok(info),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

pub(super) fn stats(studio: &mut Studio) -> Result<PatternStatsView, ToolError> {
    let read = Query::PatternStats {
        pattern: None,
        drum_only: false,
    };
    match studio.request(RequestPayload::Query(read))? {
        Response::PatternStats(stats) => Ok(stats),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// The ticks `bars` cover.
pub(super) fn range_of(bars: Option<BarsArg>, info: &ProjectInfo) -> Result<RangeSpec, ToolError> {
    let Some(BarsArg { first, count }) = bars else {
        return Ok(RangeSpec::Song);
    };
    if first == 0 || count == 0 {
        return Err(ToolError::Arguments(
            "bars.first counts from 1 and bars.count is at least 1".into(),
        ));
    }
    let bar = info.ticks_per_bar.0;
    let start = u64::from(first - 1) * bar;
    if start >= info.song_length.0 {
        return Err(ToolError::Arguments(format!(
            "bar {first} is past the end of the song, which has {} bars",
            info.song_length.0.div_ceil(bar.max(1))
        )));
    }
    Ok(RangeSpec::Ticks {
        start: Tick(start),
        end: Tick(start + u64::from(count) * bar),
    })
}

/// Renders `range` through the session or the app and reads it back.
pub(super) fn render_mix(studio: &mut Studio, range: RangeSpec) -> Result<Heard, ToolError> {
    let dir = tempfile::Builder::new()
        .prefix(RENDER_REPORT_DIR_PREFIX)
        .tempdir()?;
    let spec = RenderSpec {
        path: dir.path().join("mix").with_extension(RENDER_EXTENSION),
        sample_rate: Some(LISTEN_RATE),
        format: None,
        bit_depth: Some(studio_control::BitDepthSpec::Float32),
        tail: Some(TailSpec::Cut),
        range: Some(range),
        mp3_kbps: None,
        ogg_quality: None,
        dither: None,
        level: None,
        pattern: None,
    };
    match studio.request(RequestPayload::Session(SessionCommand::Render(spec)))? {
        Response::Rendered(file) => Heard::open(&file.path),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// The project's panels: the full mix, or each track alone.
fn project_shots(studio: &mut Studio, args: &ViewArgs) -> Result<Vec<Shot>, ToolError> {
    let info = info(studio)?;
    if info.clips == 0 {
        return Err(ToolError::Arguments(
            "the playlist has no clips, so there is nothing to draw".into(),
        ));
    }
    let range = range_of(args.bars, &info)?;
    let first_bar = f64::from(args.bars.map_or(1, |bars| bars.first));
    let bar_secs = info.ticks_per_bar.0 as f64 / f64::from(info.ppq) * 60.0 / info.tempo_bpm;
    let sections: Vec<(f64, String)> = stats(studio)?
        .sections
        .into_iter()
        .filter_map(|section| {
            let bar = section.start.0 as f64 / info.ticks_per_bar.0.max(1) as f64;
            Some(((bar - first_bar + 1.0) * bar_secs, section.name?))
        })
        .collect();
    let shot = |title: String, heard: &Heard| Shot {
        title,
        mono: heard.mono(),
        start_secs: 0.0,
        bars: Some(BarGrid {
            bar_secs,
            first_bar,
        }),
        sections: sections.clone(),
    };
    if args.tracks.is_empty() {
        let mix = render_mix(studio, range)?;
        return Ok(vec![shot(format!("{} (bars)", info.name), &mix)]);
    }
    let project = studio.project_copy()?;
    let renderer = SongRenderer::new(
        &project,
        studio.registry(),
        LISTEN_RATE,
        range,
        TailSpec::Cut,
    )?;
    let titles = args
        .tracks
        .iter()
        .map(|index| {
            let strip = project
                .mixer_track(MixerTrackIndex(*index))
                .ok_or_else(|| ToolError::Arguments(format!("no mixer track {index}")))?;
            Ok(format!("{index} {} (bars)", strip.name))
        })
        .collect::<Result<Vec<String>, ToolError>>()?;
    let alone: Vec<Project> = args
        .tracks
        .iter()
        .map(|index| isolate_track(&project, MixerTrackIndex(*index)))
        .collect();
    let heard = renderer.render_each(&alone, Heard::from)?;
    Ok(titles
        .into_iter()
        .zip(&heard)
        .map(|(title, heard)| shot(title, heard))
        .collect())
}

fn file_shot(file: &FileArg) -> Result<Shot, ToolError> {
    check_audio_file(&file.path)?;
    let heard = Heard::open(&file.path)?;
    let end = file.end_secs.unwrap_or(f64::INFINITY);
    if end <= file.start_secs || file.start_secs >= heard.seconds() {
        return Err(ToolError::Arguments(format!(
            "{} to {end} s holds nothing of {}, which is {:.2} s long",
            file.start_secs,
            file.path.display(),
            heard.seconds()
        )));
    }
    let name = file.path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(Shot {
        title: format!("{name} (seconds)"),
        mono: heard.part(file.start_secs, end).mono(),
        start_secs: file.start_secs,
        bars: None,
        sections: Vec::new(),
    })
}

fn view_audio(studio: &mut Studio, args: ViewArgs) -> ToolResult {
    let project = args.project.unwrap_or(args.files.is_empty());
    let own = if project { args.tracks.len().max(1) } else { 0 };
    let panels = own + args.files.len();
    if panels == 0 || panels > PANELS_MAX {
        return Err(ToolError::Arguments(format!(
            "asked for {panels} panels; one picture holds 1 to {PANELS_MAX}"
        )));
    }
    let mut shots = if project {
        project_shots(studio, &args)?
    } else {
        Vec::new()
    };
    for file in &args.files {
        shots.push(file_shot(file)?);
    }
    write(&shots, args.output, "view")
}

/// The pictures a result names, read for the client.
pub fn image_paths(result: &Value) -> Vec<&Path> {
    result
        .get(IMAGES_KEY)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(Path::new)
        .collect()
}

pub(super) fn register(registry: &mut ToolRegistry) {
    registry.add::<ViewArgs, _>(
        "view_audio",
        "See what the sound looks like: a picture with a waveform (red where it clips) over a \
         spectrogram, low notes at the bottom, one panel per source on one color scale. Draws \
         the project's mix, or tracks alone, over bars; files adds audio files such as a \
         reference to compare with. Use the whole song for structure, 2 to 4 bars for kick, 808 \
         and hat timing and tails. Numbers can match while the picture shows a different sound, \
         so look before you call a sound done. Tracks need a saved project in live mode.",
        Effect::Read,
        view_audio,
    );
}
