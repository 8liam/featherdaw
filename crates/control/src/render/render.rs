//! Renders a project to an audio file the way the app's export does, one
//! file per mixer track, or a group of clips to audio for consolidate.

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_core::{
    ClipId, ClipSource, EditError, EngineCommand, MixerTrack, MixerTrackIndex, PatternId,
    PlaylistTrackId, ProcessorKey, Project, RenderSong, SamplePool, Tick,
};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{
    BitDepth, ExportOptions, ExportReport, LevelMode, RenderRange, apply_dither,
    export_wav_with_progress, render_offline,
};
use studio_media::{EncodeFormat, FlacBits, encode_file};
use studio_plugin::config::MIN_SAMPLE_RATE;
use studio_plugin::{ProcessSetup, Registry};
use studio_project::{ProcessorHost, compile_offline_hosted};

use super::files::{RenderFile, render_files};
use super::isolate::isolate_track;
use super::types::{Consolidation, RenderOptions, RenderSettings, StemJob, StemSettings};
use crate::command::{Command, PatternClipSpec};
use crate::config::{
    BOUNCE_PATTERN_LABEL, CONSOLIDATE_FILE_STEM, CONSOLIDATE_LABEL, CONSOLIDATE_MASTER_GAIN,
    CONSOLIDATE_MAX_FILES, FLAC_EXTENSION, LEVEL_GAIN_RANGE, LOUDNESS_TARGET_RANGE,
    MASTER_STEM_NAME, MAX_SONG_TICKS, MP3_EXTENSION, NORMALIZE_CEILING_RANGE, OGG_EXTENSION,
    OGG_QUALITY_MAX, OGG_QUALITY_MIN, RENDER_SAMPLE_RATE_MAX, STEM_SEPARATOR,
    TRUE_PEAK_CEILING_RANGE, WAV_EXTENSION,
};
use crate::error::{ControlError, Invalid};
use crate::model::{AudioFormatSpec, BitDepthSpec, RangeSpec};
use crate::view::{LoudnessReport, RenderReport, Response, StemsReport};

/// The format a path's extension names, if any.
pub fn format_of_path(path: &Path) -> Option<AudioFormatSpec> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    [
        AudioFormatSpec::Wav,
        AudioFormatSpec::Flac,
        AudioFormatSpec::Mp3,
        AudioFormatSpec::Ogg,
    ]
    .into_iter()
    .find(|format| extension_of(*format) == extension)
}

/// File extension of a format.
pub fn extension_of(format: AudioFormatSpec) -> &'static str {
    match format {
        AudioFormatSpec::Wav => WAV_EXTENSION,
        AudioFormatSpec::Flac => FLAC_EXTENSION,
        AudioFormatSpec::Mp3 => MP3_EXTENSION,
        AudioFormatSpec::Ogg => OGG_EXTENSION,
    }
}

fn check_options(options: &RenderOptions) -> Result<(), Invalid> {
    check_sample_rate(options.sample_rate)?;
    if options.bit_depth == BitDepthSpec::Float32 && options.format != AudioFormatSpec::Wav {
        return Err(Invalid::FloatDepth(options.format));
    }
    if !(OGG_QUALITY_MIN..=OGG_QUALITY_MAX).contains(&options.ogg_quality) {
        return Err(Invalid::OggQuality(options.ogg_quality));
    }
    check_level(options.level)
}

pub(super) fn check_sample_rate(sample_rate: u32) -> Result<(), Invalid> {
    if (MIN_SAMPLE_RATE..=RENDER_SAMPLE_RATE_MAX).contains(&sample_rate) {
        Ok(())
    } else {
        Err(Invalid::SampleRate(sample_rate))
    }
}

fn check_level(level: LevelMode) -> Result<(), Invalid> {
    let within = |name: &'static str, value: f32, range: std::ops::RangeInclusive<f32>| {
        if range.contains(&value) {
            Ok(())
        } else {
            Err(Invalid::Level {
                name,
                value,
                min: *range.start(),
                max: *range.end(),
            })
        }
    };
    match level {
        LevelMode::Off => Ok(()),
        LevelMode::Normalize { ceiling_db } => {
            within("ceiling_dbfs", ceiling_db, NORMALIZE_CEILING_RANGE)
        }
        LevelMode::Loudness { lufs, true_peak_db } => {
            within("lufs", lufs, LOUDNESS_TARGET_RANGE)?;
            within("true_peak_dbtp", true_peak_db, TRUE_PEAK_CEILING_RANGE)
        }
        LevelMode::Gain { db } => within("gain_db", db, LEVEL_GAIN_RANGE),
    }
}

/// `project` as `options.pattern` asks: the project itself, or for pattern
/// mode a copy whose playlist holds only that pattern from tick 0 on an
/// unmuted track, without song automation.
pub fn source_project<'a>(
    project: &'a Project,
    options: &RenderOptions,
) -> Result<std::borrow::Cow<'a, Project>, ControlError> {
    let Some(pattern) = options.pattern else {
        return Ok(std::borrow::Cow::Borrowed(project));
    };
    let mut copy = project.clone();
    copy.playlist.clips.clear();
    copy.playlist.loop_region = None;
    let track = copy
        .playlist
        .tracks
        .first()
        .map(|row| row.id)
        .ok_or(Invalid::NoClips)?;
    crate::apply::apply(
        &mut copy,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick::ZERO,
                length: None,
            }],
        },
    )?;
    if let Some(row) = copy.playlist.tracks.first_mut() {
        row.muted = false;
    }
    Ok(std::borrow::Cow::Owned(copy))
}

fn check_path(path: &Path, format: AudioFormatSpec) -> Result<(), Invalid> {
    if format_of_path(path) == Some(format) {
        Ok(())
    } else {
        Err(Invalid::FormatExtension {
            path: path.to_path_buf(),
            format,
            extension: extension_of(format),
        })
    }
}

/// The song stretch `range` names in `project`; `None` is the whole song.
pub fn resolve_range(project: &Project, range: RangeSpec) -> Result<Option<RenderRange>, Invalid> {
    let (start, end) = match range {
        RangeSpec::Song => return Ok(None),
        RangeSpec::LoopRegion => {
            let region = project.playlist.loop_region.ok_or(Invalid::NoLoopRegion)?;
            (region.start, region.end)
        }
        RangeSpec::Ticks { start, end } => (start, end),
    };
    if end <= start {
        return Err(Invalid::EmptyRange {
            start: start.0,
            end: end.0,
        });
    }
    if end.0 > MAX_SONG_TICKS {
        return Err(Invalid::PastSongEnd(end.0));
    }
    Ok(Some(RenderRange { start, end }))
}

/// Decodes every sample of `project` at `sample_rate`, several at once.
/// Samples that cannot be decoded play silent and are returned by path.
pub fn decode_samples(project: &Project, sample_rate: u32) -> (SamplePool, Vec<PathBuf>) {
    let mut pool = SamplePool::new();
    let mut skipped = Vec::new();
    let paths: Vec<&Path> = project
        .samples
        .iter()
        .map(|sample| sample.path.as_path())
        .collect();
    let decoded = studio_media::decode_files(&paths, sample_rate);
    for (sample, result) in project.samples.iter().zip(decoded) {
        match result {
            Ok(buffer) => {
                pool.insert(sample.id, Arc::new(buffer));
            }
            Err(error) => {
                tracing::warn!(%error, path = %sample.path.display(), "sample skipped in render");
                skipped.push(sample.path.clone());
            }
        }
    }
    (pool, skipped)
}

fn encode_format(options: &RenderOptions) -> Option<EncodeFormat> {
    match options.format {
        AudioFormatSpec::Wav => None,
        AudioFormatSpec::Flac => Some(EncodeFormat::Flac {
            bits: match options.bit_depth {
                BitDepthSpec::Pcm16 => FlacBits::Sixteen,
                BitDepthSpec::Pcm24 | BitDepthSpec::Float32 => FlacBits::TwentyFour,
            },
        }),
        AudioFormatSpec::Mp3 => Some(EncodeFormat::Mp3 {
            kbps: options.mp3_kbps,
        }),
        AudioFormatSpec::Ogg => Some(EncodeFormat::Ogg {
            quality: f32::from(options.ogg_quality),
        }),
    }
}

/// Renders a compiled song to `path` in `options.format`, over `range`,
/// with the level and dither `options` ask for.
/// Reports progress from 0 to 1; returning `Break` stops the render, removes
/// any partial file and returns `Ok(None)`.
pub fn render_song_file(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    path: &Path,
    options: &RenderOptions,
    range: Option<RenderRange>,
    progress: impl FnMut(f32) -> ControlFlow<()>,
) -> Result<Option<ExportReport>, ControlError> {
    check_options(options)?;
    check_path(path, options.format)?;
    let export = ExportOptions {
        bit_depth: BitDepth::from(options.bit_depth),
        tail: options.tail.into(),
        range,
        // Only WAV is quantized by the engine; FLAC is dithered below.
        dither: options.dither && options.format == AudioFormatSpec::Wav,
        level: options.level,
    };
    render_with(song, setup, path, options, &export, progress)
}

/// `render_song_file` with the engine options already worked out, so a
/// stem can take the master's gain.
fn render_with(
    song: &RenderSong,
    setup: Vec<EngineCommand>,
    path: &Path,
    options: &RenderOptions,
    export: &ExportOptions,
    progress: impl FnMut(f32) -> ControlFlow<()>,
) -> Result<Option<ExportReport>, ControlError> {
    let Some(format) = encode_format(options) else {
        return Ok(export_wav_with_progress(
            song,
            setup,
            options.sample_rate,
            export,
            path,
            progress,
        )?);
    };
    let Some(mut audio) = render_offline(song, setup, options.sample_rate, export, progress)?
    else {
        return Ok(None);
    };
    let report = ExportReport::from(&audio);
    if let EncodeFormat::Flac { bits } = format
        && options.dither
    {
        let depth = match bits {
            FlacBits::Sixteen => BitDepth::Sixteen,
            FlacBits::TwentyFour => BitDepth::TwentyFour,
        };
        apply_dither(&mut audio.samples, depth);
    }
    encode_file(
        path,
        &audio.samples,
        audio.channels,
        audio.sample_rate,
        format,
    )?;
    Ok(Some(report))
}

fn render_compiled(
    project: &Project,
    pool: &SamplePool,
    registry: &Arc<Registry>,
    path: &Path,
    options: &RenderOptions,
    range: Option<RenderRange>,
) -> Result<ExportReport, ControlError> {
    let setup = ProcessSetup {
        sample_rate: options.sample_rate,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    // The host keeps hosted plugins' controllers alive until the render
    // ends, so they shut down on this thread after their processors.
    let (song, processors, host) =
        compile_offline_hosted(project, pool, Arc::clone(registry), setup);
    // Progress never stops this render, so a report always comes back.
    let report = render_song_file(&song, processors, path, options, range, |_| {
        ControlFlow::Continue(())
    });
    let plugins = check_plugins(&host);
    drop(host);
    let report = report?.unwrap_or_default();
    if let Err(error) = plugins {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(report)
}

/// Fails when a sandboxed plugin of a finished render crashed, since it was
/// silent from then on.
pub fn check_plugins(host: &ProcessorHost) -> Result<(), ControlError> {
    let Some((key, reason)) = host.crashes().next() else {
        return Ok(());
    };
    let owner = match key {
        ProcessorKey::Channel(id) => format!("channel {}", id.0),
        ProcessorKey::Effect(id) => format!("effect slot {}", id.0),
        ProcessorKey::ChannelNode { channel, node } => {
            format!("node {} of channel {}", node.0, channel.0)
        }
        ProcessorKey::EffectNode { slot, node } => {
            format!("node {} of effect slot {}", node.0, slot.0)
        }
    };
    Err(ControlError::PluginCrashed { owner, reason })
}

pub(super) fn seconds(frames: u64, sample_rate: u32) -> f64 {
    frames as f64 / f64::from(sample_rate.max(1))
}

/// Decodes every sample, compiles the song and writes the file in the
/// format `settings` names (WAV, FLAC, MP3 or Ogg). Samples that cannot be
/// decoded play silent and are listed in the report. Blocking.
pub fn render_wav(
    project: &Project,
    registry: Arc<Registry>,
    settings: &RenderSettings,
) -> Result<RenderReport, ControlError> {
    let options = &settings.options;
    check_options(options)?;
    check_path(&settings.path, options.format)?;
    let project = source_project(project, options)?;
    let range = resolve_range(&project, options.range)?;
    let (pool, skipped_samples) = decode_samples(&project, options.sample_rate);
    let report = render_compiled(&project, &pool, &registry, &settings.path, options, range)?;
    Ok(RenderReport {
        path: settings.path.clone(),
        sample_rate: options.sample_rate,
        frames: report.frames,
        seconds: seconds(report.frames, options.sample_rate),
        peak: report.peak,
        loudness: LoudnessReport::from(&report),
        skipped_samples,
    })
}

/// Mixer tracks that get a stem: inserts fed by a channel, and the inserts
/// those route or send to, without master and muted inserts.
pub fn stem_tracks(project: &Project) -> Vec<MixerTrackIndex> {
    let mut found: BTreeSet<MixerTrackIndex> = project
        .channels
        .iter()
        .map(|channel| channel.mixer_track)
        .filter(|index| *index != MixerTrackIndex::MASTER)
        .collect();
    let mut queue: Vec<MixerTrackIndex> = found.iter().copied().collect();
    while let Some(index) = queue.pop() {
        let Some(track) = project.mixer_track(index) else {
            continue;
        };
        let targets = std::iter::once(track.route_to).chain(track.sends.iter().map(|send| send.to));
        for target in targets {
            if target != MixerTrackIndex::MASTER
                && project.mixer_track(target).is_some()
                && found.insert(target)
            {
                queue.push(target);
            }
        }
    }
    found
        .into_iter()
        .filter(|index| {
            project
                .mixer_track(*index)
                .is_some_and(|track| !track.muted)
        })
        .collect()
}

/// `name` with characters that are unsafe in file names replaced.
fn file_safe(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The files of a stem render: the master mix first, then every track
/// from `stem_tracks` soloed, each with the project copy to render.
pub fn plan_stems(project: &Project, settings: &StemSettings) -> Vec<StemJob> {
    let extension = extension_of(settings.options.format);
    let base = file_safe(&settings.name);
    let file = |label: &str| {
        settings
            .dir
            .join(format!("{base}{STEM_SEPARATOR}{label}.{extension}"))
    };
    let mut jobs = vec![StemJob {
        track: MixerTrackIndex::MASTER,
        name: MASTER_STEM_NAME.to_owned(),
        path: file(MASTER_STEM_NAME),
        project: project.clone(),
    }];
    for index in stem_tracks(project) {
        let name = project
            .mixer_track(index)
            .map_or_else(String::new, |track| track.name.clone());
        jobs.push(StemJob {
            track: index,
            path: file(&format!("{:02} {}", index.0, file_safe(&name))),
            name,
            project: isolate_track(project, index),
        });
    }
    jobs
}

/// The options of every stem file after the master: the master's level
/// gain as a fixed gain, so the stems still sum to the master file.
pub fn stem_options(options: &RenderOptions, master: &ExportReport) -> RenderOptions {
    let level = match options.level {
        LevelMode::Off => LevelMode::Off,
        _ => LevelMode::Gain { db: master.gain_db },
    };
    RenderOptions {
        level,
        ..options.clone()
    }
}

/// Checks stem settings before anything renders. `project` is the source
/// project `source_project` gives.
pub fn check_stems(
    project: &Project,
    settings: &StemSettings,
) -> Result<Option<RenderRange>, ControlError> {
    check_options(&settings.options)?;
    if !settings.dir.is_absolute() || !settings.dir.is_dir() {
        return Err(Invalid::Folder(settings.dir.clone()).into());
    }
    Ok(resolve_range(project, settings.options.range)?)
}

/// Renders the master mix and one file per mixer track (FL's "split mixer
/// tracks"). Each track file is the track alone through the master, so on
/// a song with flat routing and no master effects the track files sum to
/// the master file. Master effects that are not linear (a limiter, a
/// compressor) break the sum. A level setting is worked out on the master
/// and its gain given to every track file. Samples are decoded once and
/// several files render at once.
/// Blocking.
pub fn render_stems(
    project: &Project,
    registry: Arc<Registry>,
    settings: &StemSettings,
) -> Result<StemsReport, ControlError> {
    let options = &settings.options;
    let project = source_project(project, options)?;
    let range = check_stems(&project, settings)?;
    let (pool, skipped_samples) = decode_samples(&project, options.sample_rate);
    let jobs = plan_stems(&project, settings);
    let setup = ProcessSetup {
        sample_rate: options.sample_rate,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let (files, hosts): (Vec<_>, Vec<_>) = jobs
        .iter()
        .map(|job| {
            let (song, processors, host) =
                compile_offline_hosted(&job.project, &pool, Arc::clone(&registry), setup);
            let path = job.path.clone();
            let file = RenderFile {
                path,
                song,
                processors,
            };
            (file, host)
        })
        .unzip();
    // Progress never stops these renders, so every report comes back.
    let reports =
        render_files(files, options, range, |_| ControlFlow::Continue(()))?.unwrap_or_default();
    for (job, host) in jobs.iter().zip(&hosts) {
        if let Err(error) = check_plugins(host) {
            let _ = std::fs::remove_file(&job.path);
            return Err(error);
        }
    }
    Ok(StemsReport {
        sample_rate: options.sample_rate,
        stems: jobs
            .iter()
            .zip(&reports)
            .map(|(job, report)| job.report(report, options.sample_rate))
            .collect(),
        skipped_samples,
    })
}

/// A file in `dir` named `stem` and a number that neither exists nor is in
/// the project's sample pool.
pub(super) fn free_render_path(
    project: &Project,
    dir: &Path,
    stem: &str,
) -> Result<PathBuf, Invalid> {
    let stem = file_safe(stem);
    (1..=CONSOLIDATE_MAX_FILES)
        .map(|n| dir.join(format!("{stem} {n}.{WAV_EXTENSION}")))
        .find(|path| !path.exists() && project.samples.iter().all(|s| &s.path != path))
        .ok_or_else(|| Invalid::Folder(dir.to_path_buf()))
}

/// Takes the master's effects and settings off `project`, with a fader at
/// `gain`.
pub(super) fn neutral_master(project: &mut Project, gain: f32) {
    let index = usize::from(MixerTrackIndex::MASTER.0);
    if let Some(master) = project.mixer.tracks.get_mut(index) {
        *master = MixerTrack::new(master.name.clone(), master.color);
        master.volume = gain;
    }
}

/// Works out a consolidate of `clips` into a new file in `dir`: the stretch
/// they cover, a project copy that plays only them (plus automation) through
/// a neutral master, and the edits that swap them for the audio. The master
/// is neutral because the audio clip plays through it again, apart from a
/// 3 dB lift that undoes the centre pan law the clip's voice adds. Renders
/// and writes nothing.
pub fn plan_consolidation(
    project: &Project,
    clips: &[ClipId],
    dir: &Path,
) -> Result<Consolidation, ControlError> {
    if clips.is_empty() {
        return Err(Invalid::NoClips.into());
    }
    if !dir.is_absolute() {
        return Err(Invalid::Folder(dir.to_path_buf()).into());
    }
    let mut chosen = Vec::with_capacity(clips.len());
    for id in clips {
        let clip = project
            .playlist
            .clips
            .iter()
            .find(|clip| clip.id == *id)
            .ok_or(EditError::ClipNotFound(*id))?;
        if matches!(clip.source, ClipSource::Automation { .. }) {
            return Err(Invalid::ConsolidateAutomation(id.0).into());
        }
        if !chosen
            .iter()
            .any(|known: &&studio_core::Clip| known.id == clip.id)
        {
            chosen.push(clip);
        }
    }
    let first = chosen
        .iter()
        .min_by_key(|clip| (clip.start, clip.id))
        .ok_or(Invalid::NoClips)?;
    let start = first.start;
    let end = chosen
        .iter()
        .map(|clip| Tick(clip.start.0.saturating_add(clip.length.0)))
        .max()
        .unwrap_or(start);
    if end <= start {
        return Err(Invalid::EmptyRange {
            start: start.0,
            end: end.0,
        }
        .into());
    }
    let ids: Vec<ClipId> = chosen.iter().map(|clip| clip.id).collect();
    let mut copy = project.clone();
    copy.playlist.clips.retain(|clip| {
        ids.contains(&clip.id) || matches!(clip.source, ClipSource::Automation { .. })
    });
    neutral_master(&mut copy, CONSOLIDATE_MASTER_GAIN);
    Ok(Consolidation {
        project: copy,
        range: RenderRange { start, end },
        path: free_render_path(project, dir, CONSOLIDATE_FILE_STEM)?,
        track: first.track,
        clips: ids,
        label: CONSOLIDATE_LABEL,
    })
}

/// Works out a bounce of `pattern` to a new file in `dir`, placed on
/// `track` at `start`: a consolidate of a pattern clip that exists only in
/// the rendered copy, so nothing in the project is replaced. The track is
/// unmuted in the copy so the render is never silent. Renders and writes
/// nothing.
pub fn plan_pattern_bounce(
    project: &Project,
    pattern: PatternId,
    track: PlaylistTrackId,
    start: Tick,
    dir: &Path,
) -> Result<Consolidation, ControlError> {
    let mut copy = project.clone();
    let placed = crate::apply::apply(
        &mut copy,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start,
                length: None,
            }],
        },
    )?;
    let Response::ClipsPlaced { clips } = placed.response else {
        return Err(Invalid::NoClips.into());
    };
    if let Some(row) = copy.playlist.tracks.iter_mut().find(|row| row.id == track) {
        row.muted = false;
    }
    let mut plan = plan_consolidation(&copy, &clips, dir)?;
    plan.path = free_render_path(project, dir, CONSOLIDATE_FILE_STEM)?;
    plan.clips.clear();
    plan.label = BOUNCE_PATTERN_LABEL;
    Ok(plan)
}

/// Options of a consolidate render: 32-bit float WAV over the clips'
/// stretch, with `tail`.
pub fn consolidate_options(
    plan: &Consolidation,
    sample_rate: u32,
    tail: crate::model::TailSpec,
) -> RenderOptions {
    RenderOptions {
        bit_depth: BitDepthSpec::Float32,
        tail,
        range: RangeSpec::Ticks {
            start: plan.range.start,
            end: plan.range.end,
        },
        ..RenderOptions::new(sample_rate)
    }
}

/// Renders a consolidate, pattern bounce or resample `plan` into its folder,
/// which is created if needed. The caller then calls `Bounce::apply`.
/// Blocking.
pub fn render_consolidation(
    plan: &Consolidation,
    registry: Arc<Registry>,
    dir: &Path,
    sample_rate: u32,
    tail: crate::model::TailSpec,
) -> Result<RenderReport, ControlError> {
    std::fs::create_dir_all(dir).map_err(|source| ControlError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    let settings = RenderSettings {
        path: plan.path.clone(),
        options: consolidate_options(plan, sample_rate, tail),
    };
    render_wav(&plan.project, registry, &settings)
}
