//! Builds a staged command plan that rebuilds a reference's style.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use studio_analysis::features::integrated_loudness;
use studio_compose::{ComposedNote, Glide};
use studio_control::{
    BitDepthSpec, Command, GlideSpec, MixerSetting, NoteSpec, PatternClipSpec, ProcessorOwner,
    RenderOptions, RenderSettings, Response, WriteMode, render_wav,
};
use studio_core::{ChannelId, EffectSlotId, MixerTrackIndex, PatternId, Project, Tick};
use studio_mixassist::{CommandPlan, Params, Recorder};
use studio_plugin::builtin::{EQ_ID, LIMITER_ID, SOFT_CLIPPER_ID};
use studio_plugin::{FactoryPreset, SoundRole, SoundTags, fx_recipe, ranked};

use crate::config::plan::*;
use crate::error::ReferenceError;
use crate::notes::{Section, Song};
use crate::types::{Part, PlanOptions, SectionPlan, StyleProfile};

/// A plan and the project it leads to.
#[derive(Debug, Clone)]
pub struct Planned {
    /// Staged commands.
    pub plan: CommandPlan,
    /// The project with the plan applied.
    pub project: Project,
    /// What the plan does, line by line.
    pub notes: Vec<String>,
}

/// A part's channel as planned.
struct PartChannel {
    part: Part,
    role: SoundRole,
    channel: ChannelId,
    insert: MixerTrackIndex,
    key: Option<u8>,
}

/// An effect added in one stage, set in the next.
struct PendingEffect {
    slot: EffectSlotId,
    processor: &'static str,
    values: Vec<(String, f64)>,
}

/// Plans a new song on top of `project` that follows `profile`: tempo,
/// channels with palette presets and insert chains, one pattern per section
/// variant, the reference's arrangement, and a master chain aimed at the
/// reference loudness. `registry` must hold the built-in processors.
pub fn plan_from_reference(
    project: &Project,
    registry: Arc<studio_plugin::Registry>,
    profile: &StyleProfile,
    options: &PlanOptions,
) -> Result<Planned, ReferenceError> {
    let sections = sections(profile, options)?;
    let used: Vec<Part> = Part::ALL
        .into_iter()
        .filter(|part| sections.iter().any(|section| section.parts.contains(part)))
        .collect();
    let meter = profile.meter.value;
    let steps_per_beat = (16 / u32::from(meter.denominator.max(1))).max(1);
    let song = Song {
        profile,
        similarity: options.similarity,
        steps_per_bar: u32::from(meter.numerator.max(1)) * steps_per_beat,
    };
    let mut notes = Vec::new();
    let mut recorder = Recorder::new(project, Arc::clone(&registry), "Reference: tempo and meter");
    recorder.run(Command::SetTempo {
        bpm: f64::from(profile.tempo.value),
    })?;
    recorder.run(Command::SetTimeSignature {
        numerator: meter.numerator,
        denominator: meter.denominator,
    })?;
    notes.push(format!(
        "Tempo {:.1} BPM, {}/{}.",
        profile.tempo.value, meter.numerator, meter.denominator
    ));

    recorder.next_stage("Reference: channels");
    let channels = add_channels(&mut recorder, profile, &used, &mut notes)?;

    recorder.next_stage("Reference: patterns");
    let patterns = write_patterns(&mut recorder, &song, &sections, &channels, options.seed)?;
    notes.push(format!(
        "{} patterns for {} sections; chords {} every {} beats{}.",
        patterns.len(),
        sections.len(),
        profile.progression.value.numerals,
        profile.progression.value.beats_per_chord,
        if used.contains(&Part::Lead) {
            ", new lead motif"
        } else {
            ""
        }
    ));

    recorder.next_stage("Reference: arrangement");
    arrange(&mut recorder, &song, &sections, &patterns)?;

    recorder.next_stage("Reference: insert effects");
    let master = options.master.unwrap_or(true);
    let mut pending = insert_effects(&mut recorder, &channels)?;
    let limiter = if master {
        let (effects, limiter) = master_chain(&mut recorder)?;
        pending.extend(effects);
        Some(limiter)
    } else {
        None
    };

    recorder.next_stage("Reference: effect settings");
    for effect in &pending {
        set_values(&mut recorder, &registry, effect)?;
    }

    if let Some(limiter) = limiter {
        recorder.next_stage("Reference: master loudness");
        let target = profile
            .mix
            .value
            .integrated_lufs
            .unwrap_or(DEFAULT_TARGET_LUFS);
        let measured = master_input_loudness(recorder.sim(), &registry)?;
        if let Some(measured) = measured {
            let gain = (target - measured).clamp(0.0, LIMITER_MAX_GAIN_DB);
            let params = Params::of(&registry, LIMITER_ID)?
                .ok_or(ReferenceError::NoPreset("master limiter"))?;
            recorder.run(Command::SetProcessorParam {
                owner: ProcessorOwner::Effect { slot: limiter },
                param: params.id(studio_mixassist::config::param_names::LIMITER_GAIN)?,
                value: Some(f64::from(gain)),
            })?;
            notes.push(format!(
                "Master: EQ, soft clipper and limiter; {gain:.1} dB of limiter gain from \
                 {measured:.1} toward {target:.1} LUFS."
            ));
        }
    }
    let (plan, project) = recorder.finish();
    Ok(Planned {
        plan,
        project,
        notes,
    })
}

/// The reference sections limited to `options.bars`, with each section's
/// parts limited to `options.parts`. A requested part the reference never
/// plays goes into its drops (or its most energetic section).
fn sections(
    profile: &StyleProfile,
    options: &PlanOptions,
) -> Result<Vec<SectionPlan>, ReferenceError> {
    let mut sections = Vec::new();
    let mut start = 0;
    for section in &profile.arrangement.value {
        let room = options.bars.map_or(section.bars, |limit| {
            limit.saturating_sub(start).min(section.bars)
        });
        if room == 0 {
            break;
        }
        sections.push(SectionPlan {
            start_bar: start,
            bars: room,
            ..section.clone()
        });
        start += room;
    }
    if sections.is_empty() {
        return Err(ReferenceError::Invalid(
            "the reference has no sections to rebuild (is it silent or very short?)".into(),
        ));
    }
    // The rebuild always carries a new melody: when the caller names no
    // parts, a lead joins the drops even if the analyzer heard none.
    let wanted = options.parts.clone().unwrap_or_else(|| vec![Part::Lead]);
    if options.parts.is_some() {
        for section in &mut sections {
            section.parts.retain(|part| wanted.contains(part));
        }
    }
    for part in &wanted {
        if !sections.iter().any(|section| section.parts.contains(part)) {
            add_to_drops(&mut sections, *part);
        }
    }
    for section in &mut sections {
        section.roles = section
            .parts
            .iter()
            .map(|part| part_role(profile, *part).as_str().to_owned())
            .collect();
    }
    Ok(sections)
}

/// Adds `part` to every drop section, or to the most energetic section
/// when there is no drop.
fn add_to_drops(sections: &mut [SectionPlan], part: Part) {
    let peak = sections
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.energy.total_cmp(&b.1.energy))
        .map_or(0, |(index, _)| index);
    let drops: Vec<usize> = sections
        .iter()
        .enumerate()
        .filter(|(_, section)| section.role == studio_analysis::song::SectionRole::Drop)
        .map(|(index, _)| index)
        .collect();
    let targets = if drops.is_empty() { vec![peak] } else { drops };
    for index in targets {
        if let Some(section) = sections.get_mut(index) {
            section.parts.push(part);
            section.parts.sort();
        }
    }
}

fn part_role(profile: &StyleProfile, part: Part) -> SoundRole {
    profile
        .sounds
        .value
        .parts
        .iter()
        .find(|sound| sound.part == part)
        .and_then(|sound| SoundRole::parse(&sound.role))
        .unwrap_or_else(|| {
            crate::profile::part_role(part, Some(profile.genre.value), &profile.mix.value.bands)
        })
}

/// The best palette preset for `role` that needs no sample pack.
fn pick(
    role: SoundRole,
    genre: &str,
    brightness: f32,
) -> Option<(&'static SoundTags, &'static FactoryPreset)> {
    ranked(role, Some(genre), Some(brightness))
        .into_iter()
        .find(|(_, preset)| preset.sample.is_none())
}

fn add_channels(
    recorder: &mut Recorder,
    profile: &StyleProfile,
    used: &[Part],
    notes: &mut Vec<String>,
) -> Result<Vec<PartChannel>, ReferenceError> {
    let genre = genre_name(profile.genre.value);
    let mut channels = Vec::with_capacity(used.len());
    let mut picked = Vec::new();
    for part in used {
        let role = part_role(profile, *part);
        let (tags, preset) = pick(role, genre, profile.sounds.value.brightness)
            .ok_or(ReferenceError::NoPreset(part.as_str()))?;
        let name = label(*part);
        let channel = match recorder.run(Command::AddInstrumentChannel {
            name: Some(name.clone()),
            processor: preset.processor.to_owned(),
            mixer_track: None,
            preset: Some(preset.id().into()),
        })? {
            Response::ChannelAdded { channel, .. } => channel,
            _ => return Err(ReferenceError::UnexpectedResponse("add_instrument_channel")),
        };
        let insert = match recorder.run(Command::AssignFreeMixerTrack { channel })? {
            Response::MixerTrackAssigned { track, .. } => track,
            _ => {
                return Err(ReferenceError::UnexpectedResponse(
                    "assign_free_mixer_track",
                ));
            }
        };
        recorder.run(Command::SetMixerTrack {
            track: insert,
            setting: MixerSetting::Name(name),
        })?;
        recorder.run(Command::SetMixerTrack {
            track: insert,
            setting: MixerSetting::Volume(volume(*part)),
        })?;
        picked.push(format!("{} {}", part.as_str(), preset.id()));
        channels.push(PartChannel {
            part: *part,
            role,
            channel,
            insert,
            key: tags.key,
        });
    }
    notes.push(format!("Sounds: {}.", picked.join(", ")));
    Ok(channels)
}

fn label(part: Part) -> String {
    let name = part.as_str();
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

fn volume(part: Part) -> f32 {
    match part {
        Part::Kick => KICK_VOLUME,
        Part::Snare => SNARE_VOLUME,
        Part::Hats => HATS_VOLUME,
        Part::Bass => BASS_VOLUME,
        Part::Chords => CHORDS_VOLUME,
        Part::Lead => LEAD_VOLUME,
    }
}

/// The palette's genre name of a compose genre.
fn genre_name(genre: studio_compose::Genre) -> &'static str {
    use studio_compose::Genre::*;
    match genre {
        Lofi => "lofi",
        Trap => "trap",
        House => "house",
        Techno => "techno",
        Drill => "drill",
        Pop => "pop",
        Cinematic => "cinematic",
        Ambient => "ambient",
        Rnb => "rnb",
        Dnb => "dnb",
        // The palette has no underground rap genres yet; trap kits and house
        // stabs are the nearest.
        Jerk | Plugg | Pluggnb | Rage | UkJerk => "trap",
        JerseyClub => "house",
    }
}

fn default_key(part: Part) -> u8 {
    match part {
        Part::Kick => KICK_KEY,
        Part::Snare => SNARE_KEY,
        _ => HAT_KEY,
    }
}

fn note_spec(note: &ComposedNote, key: u8) -> NoteSpec {
    NoteSpec {
        start: note.start,
        length: Tick(note.length.0.max(1)),
        key,
        velocity: Some(note.velocity.clamp(0.0, 1.0)),
        glide: match note.glide {
            Glide::Off => None,
            Glide::Slide => Some(GlideSpec::Slide),
            Glide::Portamento => Some(GlideSpec::Portamento),
        },
        ..NoteSpec::default()
    }
}

/// Pattern of each section variant: same group, length and parts.
type Variants = BTreeMap<(String, u32, Vec<Part>), PatternId>;

fn write_patterns(
    recorder: &mut Recorder,
    song: &Song,
    sections: &[SectionPlan],
    channels: &[PartChannel],
    seed: u64,
) -> Result<Variants, ReferenceError> {
    let mut variants = Variants::new();
    let mut groups: Vec<String> = Vec::new();
    for section in sections {
        let key = (section.group.clone(), section.bars, section.parts.clone());
        if variants.contains_key(&key) {
            continue;
        }
        let group_index = match groups.iter().position(|group| *group == section.group) {
            Some(index) => index,
            None => {
                groups.push(section.group.clone());
                groups.len() - 1
            }
        };
        let same_group = variants
            .keys()
            .filter(|(group, ..)| *group == section.group)
            .count();
        let mut name = format!("{} {:?}", section.group, section.role);
        if same_group > 0 {
            name.push_str(&format!(" {}", same_group + 1));
        }
        let pattern = match recorder.run(Command::CreatePattern {
            name: Some(name),
            color: None,
            length_steps: Some(section.bars * song.steps_per_bar),
            index: None,
        })? {
            Response::PatternCreated { pattern } => pattern,
            _ => return Err(ReferenceError::UnexpectedResponse("create_pattern")),
        };
        let shape = Section {
            bars: section.bars,
            parts: &section.parts,
            energy: section.energy,
            seed: seed ^ (group_index as u64 + 1).wrapping_mul(GROUP_SEED_SALT),
        };
        write_section(recorder, song, &shape, pattern, channels)?;
        variants.insert(key, pattern);
    }
    Ok(variants)
}

fn write_section(
    recorder: &mut Recorder,
    song: &Song,
    section: &Section,
    pattern: PatternId,
    channels: &[PartChannel],
) -> Result<(), ReferenceError> {
    let channel_of = |part: Part| channels.iter().find(|channel| channel.part == part);
    let mut lanes: BTreeMap<Part, Vec<NoteSpec>> = BTreeMap::new();
    for hit in song.drums(section)? {
        let Some(channel) = channel_of(hit.part) else {
            continue;
        };
        let key = hit
            .key
            .filter(|_| channel.role != SoundRole::Kick)
            .or(channel.key)
            .unwrap_or_else(|| default_key(hit.part));
        lanes
            .entry(hit.part)
            .or_default()
            .push(note_spec(&hit.note, key));
    }
    for part in [Part::Chords, Part::Bass, Part::Lead] {
        if !section.parts.contains(&part) || channel_of(part).is_none() {
            continue;
        }
        let generated = match part {
            Part::Chords => song.chords(section)?,
            Part::Bass => song.bass(section)?,
            _ => song.lead(section)?,
        };
        let specs = generated
            .iter()
            .map(|note| note_spec(note, note.key))
            .collect();
        lanes.insert(part, specs);
    }
    for (part, notes) in lanes {
        let Some(channel) = channel_of(part) else {
            continue;
        };
        if notes.is_empty() {
            continue;
        }
        recorder.run(Command::WriteNotes {
            pattern,
            channel: channel.channel,
            notes,
            mode: WriteMode::ReplaceLane,
        })?;
    }
    Ok(())
}

fn arrange(
    recorder: &mut Recorder,
    song: &Song,
    sections: &[SectionPlan],
    variants: &Variants,
) -> Result<(), ReferenceError> {
    let track = match recorder.run(Command::AddPlaylistTrack {
        name: Some(ARRANGEMENT_TRACK.to_owned()),
        index: None,
    })? {
        Response::TrackAdded { track } => track,
        _ => return Err(ReferenceError::UnexpectedResponse("add_playlist_track")),
    };
    let bar_ticks = u64::from(song.steps_per_bar) * TICKS_PER_STEP;
    let clips: Vec<PatternClipSpec> = sections
        .iter()
        .filter_map(|section| {
            let key = (section.group.clone(), section.bars, section.parts.clone());
            variants.get(&key).map(|pattern| PatternClipSpec {
                track,
                pattern: *pattern,
                start: Tick(u64::from(section.start_bar) * bar_ticks),
                length: None,
            })
        })
        .collect();
    recorder.run(Command::PlacePatternClips { clips })?;
    Ok(())
}

fn add_effect(
    recorder: &mut Recorder,
    track: MixerTrackIndex,
    processor: &str,
) -> Result<EffectSlotId, ReferenceError> {
    match recorder.run(Command::AddEffect {
        track,
        processor: processor.to_owned(),
        index: None,
    })? {
        Response::EffectAdded { slot } => Ok(slot),
        _ => Err(ReferenceError::UnexpectedResponse("add_effect")),
    }
}

fn insert_effects(
    recorder: &mut Recorder,
    channels: &[PartChannel],
) -> Result<Vec<PendingEffect>, ReferenceError> {
    let mut pending = Vec::new();
    for channel in channels {
        let Some(recipe) = fx_recipe(channel.role) else {
            continue;
        };
        for step in recipe.steps {
            let slot = add_effect(recorder, channel.insert, step.processor)?;
            pending.push(PendingEffect {
                slot,
                processor: step.processor,
                values: step
                    .values
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), *value))
                    .collect(),
            });
        }
    }
    Ok(pending)
}

/// Master EQ (shelves and three peaks on at 0 dB, ready for suggested
/// moves), soft clipper and limiter. Returns the effects to set and the
/// limiter slot.
fn master_chain(
    recorder: &mut Recorder,
) -> Result<(Vec<PendingEffect>, EffectSlotId), ReferenceError> {
    let master = MixerTrackIndex::MASTER;
    let eq = add_effect(recorder, master, EQ_ID)?;
    let clipper = add_effect(recorder, master, SOFT_CLIPPER_ID)?;
    let limiter = add_effect(recorder, master, LIMITER_ID)?;
    let mut eq_values = Vec::new();
    for band in [EQ_LOW_SHELF, EQ_HIGH_SHELF] {
        eq_values.push((format!("{band}{EQ_ON_SUFFIX}"), TOGGLE_ON));
    }
    for (band, freq) in MASTER_EQ_PEAKS {
        eq_values.push((format!("{band}{EQ_FREQ_SUFFIX}"), freq));
        eq_values.push((format!("{band}{EQ_ON_SUFFIX}"), TOGGLE_ON));
    }
    let effects = vec![
        PendingEffect {
            slot: eq,
            processor: EQ_ID,
            values: eq_values,
        },
        PendingEffect {
            slot: clipper,
            processor: SOFT_CLIPPER_ID,
            values: Vec::new(),
        },
        PendingEffect {
            slot: limiter,
            processor: LIMITER_ID,
            values: vec![(
                studio_mixassist::config::param_names::LIMITER_CEILING.to_owned(),
                LIMITER_CEILING_DBFS,
            )],
        },
    ];
    Ok((effects, limiter))
}

fn set_values(
    recorder: &mut Recorder,
    registry: &studio_plugin::Registry,
    effect: &PendingEffect,
) -> Result<(), ReferenceError> {
    if effect.values.is_empty() {
        return Ok(());
    }
    let params =
        Params::of(registry, effect.processor)?.ok_or(ReferenceError::NoPreset("insert effect"))?;
    for (name, value) in &effect.values {
        recorder.run(Command::SetProcessorParam {
            owner: ProcessorOwner::Effect { slot: effect.slot },
            param: params.id(name)?,
            value: Some(*value),
        })?;
    }
    Ok(())
}

/// Integrated loudness of the master input: master effects off.
fn master_input_loudness(
    project: &Project,
    registry: &Arc<studio_plugin::Registry>,
) -> Result<Option<f32>, ReferenceError> {
    let mut copy = project.clone();
    if let Some(master) = copy
        .mixer
        .tracks
        .get_mut(usize::from(MixerTrackIndex::MASTER.0))
    {
        for slot in &mut master.effects {
            slot.enabled = false;
        }
    }
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("measure.wav");
    render(&copy, registry, &path, MEASURE_SAMPLE_RATE)?;
    loudness_of(&path)
}

/// Renders `project` to a 24-bit WAV file.
pub fn render(
    project: &Project,
    registry: &Arc<studio_plugin::Registry>,
    path: &Path,
    sample_rate: u32,
) -> Result<(), ReferenceError> {
    let settings = RenderSettings {
        path: path.to_path_buf(),
        options: RenderOptions {
            bit_depth: BitDepthSpec::Pcm24,
            ..RenderOptions::new(sample_rate)
        },
    };
    render_wav(project, Arc::clone(registry), &settings)?;
    Ok(())
}

/// Integrated loudness of a WAV file, channel powers summed as BS.1770 does.
pub fn loudness_of(path: &Path) -> Result<Option<f32>, ReferenceError> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let count = usize::from(spec.channels.max(1));
    let full_scale = (1_i64 << spec.bits_per_sample.saturating_sub(1)) as f32;
    let mut channels = vec![Vec::new(); count];
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for (index, sample) in reader.samples::<i32>().enumerate() {
                channels[index % count].push(sample? as f32 / full_scale);
            }
        }
        hound::SampleFormat::Float => {
            for (index, sample) in reader.samples::<f32>().enumerate() {
                channels[index % count].push(sample?);
            }
        }
    }
    let power: f32 = channels
        .iter()
        .filter_map(|channel| integrated_loudness(channel, spec.sample_rate))
        .map(|lufs| 10.0_f32.powf(lufs / 10.0))
        .sum();
    Ok((power > 0.0).then(|| 10.0 * power.log10()))
}
