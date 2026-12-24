//! `audition_sounds`: plays presets, samples or channels alone and measures
//! what comes out.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_analysis::features::{note_name, root_pitch};
use studio_control::{
    Command, NoteSpec, PatternClipSpec, PresetSpec, RangeSpec, Response, SongRenderer, TailSpec,
    WriteMode, apply, isolate_track,
};
use studio_core::{ChannelId, ChannelKind, MixerTrackIndex, PatternId, Project, Tick};
use studio_plugin::factory_entries;

use super::super::registry::{Effect, ToolRegistry, ToolResult};
use super::config::*;
use super::heard::{Heard, round1, round2};
use super::view_audio::contact_sheet;
use crate::backend::Studio;
use crate::config::IMAGES_KEY;
use crate::error::ToolError;
use crate::paths::check_in_library;

/// One sound to play.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SoundArg {
    /// Factory instrument preset id from list_presets.
    Preset(String),
    /// Absolute path of a library sample, played at its recorded pitch.
    Sample(PathBuf),
    /// Channel id of the project, heard through its mixer track's effects.
    Channel(u32),
}

/// Arguments of `audition_sounds`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditionArgs {
    /// Sounds to compare, such as [{"preset": "..."}, {"sample": "/..."},
    /// {"channel": 3}]; at most 24.
    pub sounds: Vec<SoundArg>,
    /// MIDI keys to play one after another, at most 8. Defaults to 60, or
    /// the root key of a sampler. Use the keys your part plays: many sounds
    /// change over the keyboard.
    #[serde(default)]
    pub keys: Vec<u8>,
    /// Seconds each key is held; defaults to 1.
    #[serde(default)]
    pub hold_secs: Option<f64>,
    /// Also return a picture of the first six sounds.
    #[serde(default)]
    pub picture: bool,
}

/// A project that holds one sound to play, and the channel that has it.
struct Setup {
    label: String,
    project: Project,
    channel: ChannelId,
    keys: Vec<u8>,
}

/// An empty song at the audition tempo.
fn blank() -> Result<Project, ToolError> {
    let mut project = Project::new_default();
    apply(&mut project, Command::SetTempo { bpm: AUDITION_BPM })?;
    Ok(project)
}

fn added(project: &mut Project, command: Command) -> Result<ChannelId, ToolError> {
    match apply(project, command)?.response {
        Response::ChannelAdded { channel, .. } => Ok(channel),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

fn root_key(project: &Project, channel: ChannelId) -> u8 {
    match project.channel(channel).map(|channel| &channel.kind) {
        Some(ChannelKind::Sampler { root_key, .. }) => *root_key,
        _ => AUDITION_KEY,
    }
}

fn setup(studio: &mut Studio, sound: &SoundArg, keys: &[u8]) -> Result<Setup, ToolError> {
    let (label, mut project, channel) = match sound {
        SoundArg::Preset(id) => {
            let entry = factory_entries()
                .find(|preset| preset.id() == *id)
                .ok_or_else(|| {
                    ToolError::Arguments(format!("no factory preset {id:?}; see list_presets"))
                })?;
            let mut project = blank()?;
            let command = Command::AddInstrumentChannel {
                name: None,
                processor: entry.processor.to_owned(),
                mixer_track: None,
                preset: Some(PresetSpec::Factory { id: id.clone() }),
            };
            let channel = added(&mut project, command)?;
            (id.clone(), project, channel)
        }
        SoundArg::Sample(path) => {
            check_in_library(path, &studio.library_config()?)?;
            let mut project = blank()?;
            let command = Command::AddSamplerChannel {
                name: None,
                sample: path.clone(),
                mixer_track: None,
                root_key: None,
            };
            let channel = added(&mut project, command)?;
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (name.into_owned(), project, channel)
        }
        SoundArg::Channel(id) => {
            let channel = ChannelId(*id);
            let mut project = studio.project_copy()?;
            let (name, track) = project
                .channel(channel)
                .map(|found| (found.name.clone(), found.mixer_track))
                .ok_or_else(|| ToolError::Arguments(format!("no channel {id}")))?;
            // Clips hold the song's notes and its automation.
            project.playlist.clips.clear();
            if let Some(found) = project
                .channels
                .iter_mut()
                .find(|found| found.id == channel)
            {
                found.muted = false;
            }
            if track != MixerTrackIndex::MASTER {
                project = isolate_track(&project, track);
            }
            if let Some(master) = project.mixer.tracks.first_mut() {
                master.effects_bypassed = true;
            }
            apply(&mut project, Command::SetTempo { bpm: AUDITION_BPM })?;
            (name, project, channel)
        }
    };
    let keys = if keys.is_empty() {
        vec![root_key(&project, channel)]
    } else {
        keys.to_vec()
    };
    project.playlist.loop_region = None;
    Ok(Setup {
        label,
        project,
        channel,
        keys,
    })
}

/// Writes the keys one after another, `slot_secs` apart, into a new pattern
/// and places it at the start of the song.
fn write_keys(setup: &mut Setup, hold_secs: f64, slot_secs: f64) -> Result<(), ToolError> {
    let ticks = |secs: f64| Tick((secs * AUDITION_TICKS_PER_SEC).round().max(1.0) as u64);
    let steps = (ticks(slot_secs * setup.keys.len() as f64).0).div_ceil(24) as u32;
    let project = &mut setup.project;
    let created = apply(
        project,
        Command::CreatePattern {
            name: None,
            length_steps: Some(steps),
            color: None,
            index: None,
        },
    )?;
    let Response::PatternCreated { pattern } = created.response else {
        return Err(ToolError::Unexpected(format!("{:?}", created.response)));
    };
    let notes = setup
        .keys
        .iter()
        .enumerate()
        .map(|(index, key)| NoteSpec {
            start: Tick(ticks(slot_secs).0 * index as u64),
            length: ticks(hold_secs),
            key: *key,
            velocity: Some(AUDITION_VELOCITY),
            ..Default::default()
        })
        .collect();
    apply(
        project,
        Command::WriteNotes {
            pattern,
            channel: setup.channel,
            notes,
            mode: WriteMode::ReplaceLane,
        },
    )?;
    place(project, pattern)
}

fn place(project: &mut Project, pattern: PatternId) -> Result<(), ToolError> {
    let track = project
        .playlist
        .tracks
        .first_mut()
        .map(|track| {
            track.muted = false;
            track.id
        })
        .ok_or_else(|| ToolError::Unexpected("the project has no playlist track".into()))?;
    apply(
        project,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick(0),
                length: None,
            }],
        },
    )?;
    Ok(())
}

/// Attack and tail of a note held for `hold_secs`: seconds until it is
/// nearly at its loudest, and seconds it rings on after the release.
fn times(mono: &[f32], hold_secs: f64) -> (f32, f32) {
    let window = ((ENVELOPE_WINDOW_SECS * LISTEN_RATE as f32) as usize).max(1);
    let levels: Vec<f32> = mono
        .chunks(window)
        .map(|chunk| (chunk.iter().map(|v| v * v).sum::<f32>() / chunk.len() as f32).sqrt())
        .collect();
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return (0.0, 0.0);
    }
    let reach = |drop: f32| loudest * 10.0_f32.powf(-drop / 20.0);
    let attack = levels
        .iter()
        .position(|level| *level >= reach(ATTACK_REACHED_DB))
        .unwrap_or(0);
    let last = levels
        .iter()
        .rposition(|level| *level >= reach(TAIL_DROP_DB))
        .unwrap_or(0);
    let seconds = |windows: usize| windows as f32 * ENVELOPE_WINDOW_SECS;
    (
        seconds(attack),
        (seconds(last + 1) - hold_secs as f32).max(0.0),
    )
}

/// Pitch one key sounds at against the key that was played.
fn tuning(mono: &[f32], key: u8) -> Value {
    let Some(pitch) = root_pitch(mono, LISTEN_RATE) else {
        return json!({"key": key, "sounds": null});
    };
    let off = (f32::from(pitch.midi) - f32::from(key)) * 100.0 + pitch.cents;
    json!({
        "key": key,
        "written": note_name(key),
        "sounds": pitch.name,
        "octaves_off": (off / 1_200.0).round(),
        "cents_off": round1(off),
        "in_tune": (off - (off / 1_200.0).round() * 1_200.0).abs() <= TUNE_LIMIT_CENTS,
        "confidence": round2(pitch.confidence),
    })
}

/// Measures a rendered setup: levels, times and color of the first key and
/// the pitch of every key.
fn measure(setup: &Setup, heard: &Heard, hold_secs: f64, slot_secs: f64) -> ToolResult {
    let first = heard.part(0.0, slot_secs);
    let scan = first.scan()?;
    let frames = 0..scan.len();
    let full = scan.level_db(frames.clone(), FULL.0, FULL.1);
    let share = |low: f32, high: f32| {
        10.0_f32.powf((scan.level_db(frames.clone(), low, high) - full) / 10.0)
    };
    let bands: serde_json::Map<String, Value> = BANDS
        .iter()
        .map(|(name, low, high)| {
            let level = scan.level_db(frames.clone(), *low, *high) - full;
            ((*name).to_owned(), json!(round1(level)))
        })
        .collect();
    let (attack, tail) = times(&first.mono(), hold_secs);
    let lufs = first.lufs();
    let pitches: Vec<Value> = setup
        .keys
        .iter()
        .enumerate()
        .map(|(index, key)| {
            let start = index as f64 * slot_secs;
            tuning(&heard.part(start, start + hold_secs).mono(), *key)
        })
        .collect();
    Ok(json!({
        "sound": setup.label,
        "silent": lufs.is_none() && first.peak_db() < -60.0,
        "lufs": lufs.map(round1),
        "gain_to_match_db": lufs.map(|lufs| round1(AUDITION_MATCH_LUFS - lufs)),
        "peak_dbfs": round1(first.peak_db()),
        "attack_ms": (attack * 1_000.0).round(),
        "tail_secs": round2(tail),
        "width_db": round1(scan.width_db(frames.clone(), ABOVE_BASS_HZ, FULL.1)),
        "bands_db": bands,
        "above_c6": round2(share(HIGH_VOICE_HZ, FULL.1)),
        "harsh_over_body_db": round1(
            scan.level_db(frames.clone(), HARSH.0, HARSH.1)
                - scan.level_db(frames, BODY.0, BODY.1)
        ),
        "pitch": pitches,
    }))
}

fn audition(studio: &mut Studio, args: AuditionArgs) -> ToolResult {
    if args.sounds.is_empty() || args.sounds.len() > AUDITION_SOUNDS_MAX {
        return Err(ToolError::Arguments(format!(
            "give 1 to {AUDITION_SOUNDS_MAX} sounds, got {}",
            args.sounds.len()
        )));
    }
    if args.keys.len() > AUDITION_KEYS_MAX || args.keys.iter().any(|key| *key > 127) {
        return Err(ToolError::Arguments(format!(
            "keys takes at most {AUDITION_KEYS_MAX} MIDI keys from 0 to 127"
        )));
    }
    let hold = args.hold_secs.unwrap_or(AUDITION_HOLD_SECS);
    if !(hold > 0.0 && hold <= AUDITION_HOLD_MAX_SECS) {
        return Err(ToolError::Arguments(format!(
            "hold_secs must be above 0 and at most {AUDITION_HOLD_MAX_SECS}"
        )));
    }
    let slot = hold + AUDITION_TAIL_SECS;
    let registry = studio.registry();
    let mut sheet = Vec::new();
    let mut results = Vec::with_capacity(args.sounds.len());
    for sound in &args.sounds {
        let mut setup = setup(studio, sound, &args.keys)?;
        write_keys(&mut setup, hold, slot)?;
        let renderer = SongRenderer::new(
            &setup.project,
            registry.clone(),
            LISTEN_RATE,
            RangeSpec::Song,
            TailSpec::Cut,
        )?;
        let heard = Heard::from(renderer.render(&setup.project)?);
        results.push(measure(&setup, &heard, hold, slot)?);
        if args.picture && sheet.len() < PANELS_MAX {
            sheet.push((setup.label, heard));
        }
    }
    let mut result = json!({"sounds": results});
    if args.picture {
        result[IMAGES_KEY] = contact_sheet(&sheet, "audition")?[IMAGES_KEY].take();
    }
    Ok(result)
}

pub(super) fn register(registry: &mut ToolRegistry) {
    registry.add::<AuditionArgs, _>(
        "audition_sounds",
        "Try presets, samples or channels before writing with them: each plays alone and is \
         measured, without changing the project. Per key it gives the pitch that sounds against \
         the key played (octaves_off: some presets sound an octave away; cents_off: tune an 808 \
         with it), and for the first key LUFS with gain_to_match_db (bring candidates to one \
         level before choosing: presets differ by over 20 dB), attack_ms, tail_secs after the \
         release, width, six bands, above_c6 (share of energy up high: small and toy-like when \
         large) and harsh_over_body_db. Pass 3 to 8 candidates per role from list_presets or \
         search_samples, with the keys the part plays. picture adds spectrograms. A channel \
         plays through its mixer effects and needs a saved project in live mode.",
        Effect::Read,
        audition,
    );
}
