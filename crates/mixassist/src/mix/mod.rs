//! Song mix assistant: measure every insert offline and suggest routing,
//! pan, EQ, compression, fader levels and a master limiter.

mod rules;

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use studio_analysis::{Analysis, analyze_file, analyze_samples};
use studio_compose::Genre;
use studio_control::{ChannelSetting, Command, MixerSetting, ProcessorOwner, apply};
use studio_core::{ChannelKind, EffectSlotId, MixerTrackIndex, Project};
use studio_plugin::Registry;
use studio_plugin::builtin::{COMPRESSOR_ID, EQ_ID, LIMITER_ID};
use studio_project::config::MIXER_VOLUME_MAX;

pub use self::rules::low_end_by_name;
use self::rules::{
    centered_by_name, compress, ducked, low_cut_hz, masking_hints, sound_class, spread,
};
use crate::config::param_names::{
    COMP_ATTACK, COMP_RATIO, COMP_RELEASE, COMP_THRESHOLD, EQ_LOW_CUT_FREQ, EQ_LOW_CUT_ON,
    LIMITER_CEILING, LIMITER_GAIN,
};
use crate::config::{
    GAIN_STAGING_PASSES, GAIN_STAGING_TOLERANCE_DB, LIMITER_CEILING_DBFS, LIMITER_MAX_GAIN_DB,
    MEASURE_SAMPLE_RATE, PAN_SPREAD, SILENT_DBFS, TARGET_LOUDNESS_LUFS, TARGET_MASTER_PEAK_DBFS,
    TOGGLE_ON, compression, genre_mode,
};
use crate::error::MixError;
use crate::measure::{Listen, from_db, measure, render};
use crate::mixer::{effect_added, find_effect, free_inserts};
use crate::params::Params;
use crate::plan::{Recorder, apply_plan, responses};
use crate::set::set_param;
use crate::types::{
    ApplyResponse, Band, LevelView, MixAnalyzeRequest, MixAnalyzeResponse, MixApplyRequest,
    MixReport, SoundClass, TrackMeasure,
};

/// Request settings with defaults filled in.
struct Settings {
    target_peak: f32,
    target_lufs: f32,
    limiter: bool,
    pan: bool,
    eq: bool,
    compression: bool,
    sample_rate: u32,
    genre: Option<Genre>,
    /// Keep rap core parts centered by name.
    center_core: bool,
    /// Gain staging never lowers a fader below this.
    fader_floor: f32,
    limiter_max_gain: f32,
    limiter_passes: usize,
}

impl Settings {
    fn from_request(request: &MixAnalyzeRequest) -> Result<Self, MixError> {
        let genre = request.genre;
        let mix = genre.map(Genre::mix_target);
        let (target_peak, fader_floor, limiter_max_gain, limiter_passes) = match genre {
            Some(_) => (
                genre_mode::TARGET_MASTER_PEAK_DBFS,
                genre_mode::FADER_FLOOR,
                genre_mode::LIMITER_MAX_GAIN_DB,
                genre_mode::LIMITER_PASSES,
            ),
            None => (
                TARGET_MASTER_PEAK_DBFS,
                0.0,
                LIMITER_MAX_GAIN_DB,
                GAIN_STAGING_PASSES,
            ),
        };
        let settings = Self {
            target_peak: request.target_peak_dbfs.unwrap_or(target_peak),
            target_lufs: request
                .target_lufs
                .or(mix.map(|mix| mix.loudness_lufs))
                .unwrap_or(TARGET_LOUDNESS_LUFS),
            limiter: request.master_limiter.unwrap_or(true),
            pan: request.pan.unwrap_or(true),
            eq: request.eq.unwrap_or(true),
            compression: request.compression.unwrap_or(true),
            sample_rate: request.measure_sample_rate.unwrap_or(MEASURE_SAMPLE_RATE),
            genre,
            center_core: mix.is_some_and(|mix| mix.center_core),
            fader_floor,
            limiter_max_gain,
            limiter_passes,
        };
        if !settings.target_peak.is_finite() || settings.target_peak > 0.0 {
            return Err(MixError::Invalid("target_peak_dbfs must be 0 or below"));
        }
        if !settings.target_lufs.is_finite() {
            return Err(MixError::Invalid("target_lufs must be finite"));
        }
        if settings.sample_rate == 0 {
            return Err(MixError::Invalid("measure_sample_rate must be positive"));
        }
        Ok(settings)
    }
}

/// One insert as measured solo.
struct Insert {
    index: MixerTrackIndex,
    name: String,
    class: SoundClass,
    level: LevelView,
    analysis: Option<Analysis>,
    volume: f32,
    pan: f32,
}

/// Measures the project and suggests commands. Changes nothing. Blocking:
/// renders every insert and the mix a few times.
pub fn mix_analyze(
    project: &Project,
    registry: Arc<Registry>,
    request: &MixAnalyzeRequest,
) -> Result<MixAnalyzeResponse, MixError> {
    let settings = Settings::from_request(request)?;
    let dir = tempfile::tempdir()?;
    let rate = settings.sample_rate;
    let master_before = render(project, &registry, dir.path().join("before.wav"), rate)?.level(0.0);
    let mut notes = Vec::new();

    let mut recorder = Recorder::new(project, Arc::clone(&registry), "Mix: routing");
    route_unrouted(&mut recorder, &mut notes)?;
    let mut inserts = measure_inserts(recorder.sim(), &registry, dir.path(), rate)?;
    if inserts.is_empty() {
        return Err(MixError::Invalid(
            "no channel plays a sample or an instrument",
        ));
    }

    recorder.next_stage("Mix: pan and effects");
    if settings.pan {
        suggest_pan(&mut recorder, &mut inserts, settings.center_core)?;
    }
    let effects = add_effects(&mut recorder, &inserts, &settings, &registry, &mut notes)?;

    recorder.next_stage("Mix: settings and levels");
    effects.configure(&mut recorder)?;
    let pre_limiter = stage_gain(
        &mut recorder,
        &mut inserts,
        &settings,
        &registry,
        dir.path(),
        &mut notes,
    )?;
    if let Some((params, slot)) = &effects.limiter {
        let param = params.id(LIMITER_GAIN)?;
        let limiter = LimiterTarget { slot: *slot, param };
        let gain = limiter.gain(
            recorder.sim(),
            &registry,
            dir.path(),
            &settings,
            pre_limiter,
            &mut notes,
        )?;
        set_param(&mut recorder, *slot, param, f64::from(gain))?;
    } else if pre_limiter
        .loudness_lufs
        .is_some_and(|lufs| lufs < settings.target_lufs)
    {
        notes.push(format!(
            "Without a master limiter the mix stays below {} LUFS.",
            settings.target_lufs
        ));
    }
    let (plan, sim) = recorder.finish();
    let master_after = render(&sim, &registry, dir.path().join("after.wav"), rate)?.level(0.0);
    if let (Some(genre), Some(reached)) = (settings.genre, master_after.loudness_lufs) {
        let short = settings.target_lufs - reached;
        if short >= genre_mode::SHORTFALL_DB {
            notes.push(format!(
                "Output reaches {reached:.1} LUFS, {short:.1} dB under the {genre:?} target of {} LUFS; raise the insert faders or the limiter gain by about {short:.1} dB.",
                settings.target_lufs
            ));
        }
    }

    let masking = masking_hints(
        &inserts
            .iter()
            .filter_map(|insert| {
                insert
                    .analysis
                    .as_ref()
                    .map(|analysis| (insert.index.0, insert.name.as_str(), &analysis.features))
            })
            .collect::<Vec<_>>(),
    );
    let (masking, handled): (Vec<_>, Vec<_>) = masking.into_iter().partition(|hint| {
        let [a, b] = hint.tracks.map(MixerTrackIndex);
        hint.band != Band::Low || !(ducked(&sim, a, b) || ducked(&sim, b, a))
    });
    for hint in handled {
        let [a, b] = hint.tracks;
        notes.push(format!(
            "Inserts {a} and {b} share the lows, but one already ducks under the other through a sidechain; no change needed."
        ));
    }
    let tracks: Vec<TrackMeasure> = inserts
        .iter()
        .map(|insert| TrackMeasure {
            track: insert.index.0,
            name: insert.name.clone(),
            class: insert.class,
            level: insert.level,
            volume_before: project
                .mixer_track(insert.index)
                .map_or(insert.volume, |track| track.volume),
            volume_after: insert.volume,
            pan_after: insert.pan,
        })
        .collect();
    let report = MixReport {
        tracks,
        master_before,
        master_pre_limiter_after: pre_limiter,
        master_after,
        masking,
        notes,
    };
    let summary = summary(&report, &settings);
    Ok(MixAnalyzeResponse {
        report,
        plan,
        summary,
    })
}

/// Applies a plan from `mix_analyze` (or `set_plan`) to `project`.
pub fn mix_apply_suggestions(
    project: &mut Project,
    request: &MixApplyRequest,
) -> Result<ApplyResponse, MixError> {
    apply_plan(project, &request.plan).map(responses)
}

fn audible(kind: &ChannelKind) -> bool {
    !matches!(kind, ChannelKind::Sampler { sample: None, .. })
}

/// Sends every audible channel that feeds master to its own free insert,
/// so each can be measured and processed alone.
fn route_unrouted(recorder: &mut Recorder, notes: &mut Vec<String>) -> Result<(), MixError> {
    let unrouted: Vec<_> = recorder
        .sim()
        .channels
        .iter()
        .filter(|channel| channel.mixer_track == MixerTrackIndex::MASTER && audible(&channel.kind))
        .map(|channel| (channel.id, channel.name.clone()))
        .collect();
    let mut free = free_inserts(recorder.sim()).into_iter();
    for (channel, name) in unrouted {
        let Some(insert) = free.next() else {
            notes.push(format!(
                "No free insert left for channel {name}; it stays on master."
            ));
            continue;
        };
        recorder.run(Command::SetChannel {
            channel,
            setting: ChannelSetting::MixerTrack(insert),
        })?;
        recorder.run(Command::SetMixerTrack {
            track: insert,
            setting: MixerSetting::Name(name),
        })?;
    }
    Ok(())
}

/// Kick or bass, when the insert or every channel that feeds it is named so.
fn named_class(project: &Project, index: MixerTrackIndex) -> Option<SoundClass> {
    let insert = project.mixer_track(index)?;
    if let Some(class) = low_end_by_name(&insert.name) {
        return Some(class);
    }
    let mut classes = project
        .channels
        .iter()
        .filter(|channel| channel.mixer_track == index && audible(&channel.kind))
        .map(|channel| low_end_by_name(&channel.name));
    let first = classes.next()??;
    classes.all(|class| class == Some(first)).then_some(first)
}

/// The class of the one sample feeding an insert, if exactly one does.
fn sample_class(project: &Project, index: MixerTrackIndex) -> Option<SoundClass> {
    let mut channels = project
        .channels
        .iter()
        .filter(|channel| channel.mixer_track == index && audible(&channel.kind));
    let only = channels.next()?;
    if channels.next().is_some() {
        return None;
    }
    let sample = match only.kind {
        ChannelKind::Sampler {
            sample: Some(sample),
            ..
        }
        | ChannelKind::AudioClip { sample } => sample,
        _ => return None,
    };
    let path: &Path = &project.sample(sample)?.path;
    analyze_file(path)
        .ok()
        .map(|analysis| sound_class(analysis.class))
}

/// Renders every insert that audible channels feed, soloed.
fn measure_inserts(
    project: &Project,
    registry: &Arc<Registry>,
    dir: &Path,
    rate: u32,
) -> Result<Vec<Insert>, MixError> {
    let mut indices: Vec<MixerTrackIndex> = project
        .channels
        .iter()
        .filter(|channel| audible(&channel.kind) && channel.mixer_track != MixerTrackIndex::MASTER)
        .map(|channel| channel.mixer_track)
        .collect();
    indices.sort_unstable();
    indices.dedup();
    let mut inserts = Vec::with_capacity(indices.len());
    for index in indices {
        let Some(track) = project.mixer_track(index) else {
            continue;
        };
        if track.muted {
            continue;
        }
        let name = format!("stem-{}", index.0);
        let (rendered, level) = measure(project, registry, dir, &name, rate, Listen::Solo(index))?;
        let silent = level.peak_dbfs <= SILENT_DBFS;
        let analysis = match silent {
            true => None,
            false => analyze_samples(&rendered.mono(), rate).ok(),
        };
        let heard = named_class(project, index).or_else(|| sample_class(project, index));
        let class = match (silent, heard, &analysis) {
            (true, _, _) => SoundClass::Silent,
            (false, Some(class), _) => class,
            (false, None, Some(analysis)) => sound_class(analysis.class),
            (false, None, None) => SoundClass::Tonal,
        };
        inserts.push(Insert {
            index,
            name: track.name.clone(),
            class,
            level,
            analysis,
            volume: track.volume,
            pan: track.pan,
        });
    }
    Ok(inserts)
}

/// Whether an insert or a channel feeding it is named as a rap core part.
fn core_part(project: &Project, insert: &Insert) -> bool {
    centered_by_name(&insert.name)
        || project
            .channels
            .iter()
            .any(|channel| channel.mixer_track == insert.index && centered_by_name(&channel.name))
}

fn suggest_pan(
    recorder: &mut Recorder,
    inserts: &mut [Insert],
    center_core: bool,
) -> Result<(), MixError> {
    let mut next = PAN_SPREAD.iter().cycle();
    for insert in inserts.iter_mut() {
        let centered = center_core && core_part(recorder.sim(), insert);
        let pan = match spread(insert.class) && !centered {
            true => next.next().copied().unwrap_or(0.0),
            false => 0.0,
        };
        if (pan - insert.pan).abs() > f32::EPSILON {
            recorder.run(Command::SetMixerTrack {
                track: insert.index,
                setting: MixerSetting::Pan(pan),
            })?;
            insert.pan = pan;
        }
    }
    Ok(())
}

/// Effects added in the effects stage, configured in the next one.
struct Effects {
    eq: Vec<(EffectSlotId, f64)>,
    eq_params: Option<Params>,
    compressors: Vec<EffectSlotId>,
    compressor_params: Option<Params>,
    limiter: Option<(Params, EffectSlotId)>,
}

impl Effects {
    fn configure(&self, recorder: &mut Recorder) -> Result<(), MixError> {
        if let Some(params) = &self.eq_params {
            for (slot, hz) in &self.eq {
                set_param(recorder, *slot, params.id(EQ_LOW_CUT_ON)?, TOGGLE_ON)?;
                set_param(recorder, *slot, params.id(EQ_LOW_CUT_FREQ)?, *hz)?;
            }
        }
        if let Some(params) = &self.compressor_params {
            for slot in &self.compressors {
                set_param(
                    recorder,
                    *slot,
                    params.id(COMP_THRESHOLD)?,
                    compression::THRESHOLD_DB,
                )?;
                set_param(recorder, *slot, params.id(COMP_RATIO)?, compression::RATIO)?;
                set_param(
                    recorder,
                    *slot,
                    params.id(COMP_ATTACK)?,
                    compression::ATTACK_MS,
                )?;
                set_param(
                    recorder,
                    *slot,
                    params.id(COMP_RELEASE)?,
                    compression::RELEASE_MS,
                )?;
            }
        }
        if let Some((params, slot)) = &self.limiter {
            set_param(
                recorder,
                *slot,
                params.id(LIMITER_CEILING)?,
                LIMITER_CEILING_DBFS,
            )?;
        }
        Ok(())
    }
}

fn add_effects(
    recorder: &mut Recorder,
    inserts: &[Insert],
    settings: &Settings,
    registry: &Registry,
    notes: &mut Vec<String>,
) -> Result<Effects, MixError> {
    let eq_params = match settings.eq {
        true => Params::of(registry, EQ_ID)?,
        false => None,
    };
    let compressor_params = match settings.compression {
        true => Params::of(registry, COMPRESSOR_ID)?,
        false => None,
    };
    let mut effects = Effects {
        eq: Vec::new(),
        eq_params,
        compressors: Vec::new(),
        compressor_params,
        limiter: None,
    };
    for insert in inserts {
        if let (Some(_), Some(hz)) = (&effects.eq_params, low_cut_hz(insert.class)) {
            if find_effect(recorder.sim(), insert.index, EQ_ID).is_some() {
                notes.push(format!(
                    "{} already has an equalizer; no low cut added.",
                    insert.name
                ));
            } else {
                let slot = effect_added(recorder.run(Command::AddEffect {
                    track: insert.index,
                    processor: EQ_ID.to_owned(),
                    index: None,
                })?)?;
                effects.eq.push((slot, hz));
            }
        }
        if effects.compressor_params.is_some()
            && compress(insert.class)
            && find_effect(recorder.sim(), insert.index, COMPRESSOR_ID).is_none()
        {
            let slot = effect_added(recorder.run(Command::AddEffect {
                track: insert.index,
                processor: COMPRESSOR_ID.to_owned(),
                index: None,
            })?)?;
            effects.compressors.push(slot);
        }
    }
    let master_volume = recorder
        .sim()
        .mixer_track(MixerTrackIndex::MASTER)
        .map_or(1.0, |track| track.volume);
    if (master_volume - 1.0).abs() > f32::EPSILON {
        recorder.run(Command::SetMixerTrack {
            track: MixerTrackIndex::MASTER,
            setting: MixerSetting::Volume(1.0),
        })?;
    }
    if settings.limiter {
        match Params::of(registry, LIMITER_ID)? {
            Some(params) => {
                let slot = match find_effect(recorder.sim(), MixerTrackIndex::MASTER, LIMITER_ID) {
                    Some(slot) => slot,
                    None => effect_added(recorder.run(Command::AddEffect {
                        track: MixerTrackIndex::MASTER,
                        processor: LIMITER_ID.to_owned(),
                        index: None,
                    })?)?,
                };
                effects.limiter = Some((params, slot));
            }
            None => notes.push("No built-in limiter; no master chain suggested.".to_owned()),
        }
    }
    Ok(effects)
}

/// The master limiter's input gain parameter.
struct LimiterTarget {
    slot: EffectSlotId,
    param: u32,
}

impl LimiterTarget {
    /// Input gain that brings the output to the target loudness, found by
    /// rendering copies of `project`. The limiter holds peaks back, so the
    /// first guess (target minus input loudness) usually falls short.
    fn gain(
        &self,
        project: &Project,
        registry: &Arc<Registry>,
        dir: &Path,
        settings: &Settings,
        input: LevelView,
        notes: &mut Vec<String>,
    ) -> Result<f32, MixError> {
        let Some(lufs) = input.loudness_lufs else {
            return Ok(0.0);
        };
        let max = settings.limiter_max_gain;
        let mut gain = (settings.target_lufs - lufs).clamp(0.0, max);
        for pass in 0..settings.limiter_passes {
            let mut copy = project.clone();
            apply(
                &mut copy,
                Command::SetProcessorParam {
                    owner: ProcessorOwner::Effect { slot: self.slot },
                    param: self.param,
                    value: Some(f64::from(gain)),
                },
            )?;
            let path = dir.join(format!("limit-{pass}.wav"));
            let output = render(&copy, registry, path, settings.sample_rate)?.level(0.0);
            let Some(reached) = output.loudness_lufs else {
                break;
            };
            let delta = settings.target_lufs - reached;
            if delta.abs() < GAIN_STAGING_TOLERANCE_DB {
                return Ok(gain);
            }
            let next = (gain + delta).clamp(0.0, max);
            if (next - gain).abs() < f32::EPSILON {
                notes.push(format!(
                    "Limiter gain stops at {gain:.1} dB; the output reaches about {reached:.1} LUFS."
                ));
                return Ok(gain);
            }
            gain = next;
        }
        Ok(gain)
    }
}

/// A copy of `project` with insert faders set.
fn with_volumes(project: &Project, inserts: &[Insert]) -> Project {
    let mut copy = project.clone();
    for insert in inserts {
        if let Some(track) = copy.mixer.tracks.get_mut(usize::from(insert.index.0)) {
            track.volume = insert.volume;
        }
    }
    copy
}

/// Scales every audible insert fader by one shared amount until the master
/// input peaks just under the target, then records the faders. Returns the master
/// input level at the chosen faders.
fn stage_gain(
    recorder: &mut Recorder,
    inserts: &mut [Insert],
    settings: &Settings,
    registry: &Arc<Registry>,
    dir: &Path,
    notes: &mut Vec<String>,
) -> Result<LevelView, MixError> {
    let rate = settings.sample_rate;
    let measure_mix = |inserts: &[Insert], pass: usize| {
        let copy = with_volumes(recorder.sim(), inserts);
        measure(
            &copy,
            registry,
            dir,
            &format!("mix-{pass}"),
            rate,
            Listen::Mix,
        )
        .map(|(_, level)| level)
    };
    let mut level = measure_mix(inserts, 0)?;
    let mut held = false;
    for pass in 1..=GAIN_STAGING_PASSES {
        // Accept a peak just under the target, never over it.
        let reached = level.peak_dbfs <= settings.target_peak
            && level.peak_dbfs > settings.target_peak - GAIN_STAGING_TOLERANCE_DB;
        if level.peak_dbfs <= SILENT_DBFS || reached {
            break;
        }
        let delta = settings.target_peak - GAIN_STAGING_TOLERANCE_DB / 2.0 - level.peak_dbfs;
        let gain = from_db(delta);
        let mut limited = false;
        for insert in inserts
            .iter_mut()
            .filter(|insert| insert.class != SoundClass::Silent)
        {
            let wanted = insert.volume * gain;
            let floor = settings.fader_floor.min(insert.volume);
            limited |= wanted > MIXER_VOLUME_MAX;
            held |= wanted < floor;
            insert.volume = wanted.clamp(floor, MIXER_VOLUME_MAX);
        }
        if limited {
            notes.push(
                "Some faders hit their maximum; the master peak may stay below target.".to_owned(),
            );
        }
        level = measure_mix(inserts, pass)?;
    }
    if held {
        notes.push(format!(
            "Faders stay at {} or above so the mix keeps its level; the master limiter catches the peaks.",
            settings.fader_floor
        ));
    }
    for insert in inserts.iter() {
        let current = recorder
            .sim()
            .mixer_track(insert.index)
            .map_or(insert.volume, |track| track.volume);
        if (current - insert.volume).abs() > f32::EPSILON {
            recorder.run(Command::SetMixerTrack {
                track: insert.index,
                setting: MixerSetting::Volume(insert.volume),
            })?;
        }
    }
    Ok(level)
}

fn level_text(level: &LevelView) -> String {
    let loudness = level
        .loudness_lufs
        .map_or_else(|| "silent".to_owned(), |lufs| format!("{lufs:.1} LUFS"));
    let clip = if level.clipping { ", CLIPPING" } else { "" };
    format!("peak {:.1} dBFS, {loudness}{clip}", level.peak_dbfs)
}

fn summary(report: &MixReport, settings: &Settings) -> String {
    let mut text = format!(
        "Master now: {}\nTargets: master input peak {} dBFS, output {} LUFS\n",
        level_text(&report.master_before),
        settings.target_peak,
        settings.target_lufs
    );
    for track in &report.tracks {
        let _ = writeln!(
            text,
            "Insert {} {} ({:?}): {} | fader {:.2} to {:.2} | pan {:+.2}",
            track.track,
            track.name,
            track.class,
            level_text(&track.level),
            track.volume_before,
            track.volume_after,
            track.pan_after,
        );
    }
    let _ = writeln!(
        text,
        "After plan: master input {}; output {}",
        level_text(&report.master_pre_limiter_after),
        level_text(&report.master_after)
    );
    for hint in &report.masking {
        let _ = writeln!(text, "Masking: {}", hint.message);
    }
    for note in &report.notes {
        let _ = writeln!(text, "Note: {note}");
    }
    text
}
