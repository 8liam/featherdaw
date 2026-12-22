//! Building a FeatherDAW project from what was read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use studio_core::{
    Automation, AutomationId, AutomationPoint, AutomationScale, AutomationTarget,
    CHANNEL_VOLUME_MAX, Channel, ChannelAutomation, ChannelId, ChannelKind, Clip, ClipSource,
    CurveShape, DEFAULT_AUTOMATION_COLOR, DEFAULT_PLAYLIST_TRACKS, EffectSlot, EffectSlotId, Glide,
    MAX_CHANNELS, MAX_EFFECT_SLOTS, MAX_LAYER_CHILDREN, MAX_MIXER_SENDS, MAX_MIXER_TRACKS,
    MixerSend, MixerTrackIndex, NOTE_FINE_PITCH_MAX, Note, NoteColor, NoteExpression, PPQ, Pattern,
    PatternId, PatternLane, PatternLength, PlaylistTrack, ProcessorKey, Project, Rgb,
    STEPS_PER_BEAT, SampleRef, TEMPO_MAX, TEMPO_MIN, Tick, TimeSignature,
};
use studio_plugin::config::BUILTIN_PREFIX;
use studio_plugin::{ParamDescriptor, ProcessorConfig, ProcessorId, Registry};

use super::automation::{self as fl_automation, FlPluginOwner, FlTarget};
use super::config::*;
use super::factory::{self, FactorySample};
use super::plugin_config::AutomatedParam;
use super::plugins::{self, Decoded};
use super::types::{
    FlAutoPoint, FlChannel, FlControl, FlInsert, FlItem, FlNote, FlParam, FlPattern, FlProject,
    FlVersion, FlpImport, SampleLookup,
};
use crate::compile::automation_scale;
use crate::config::MIXER_VOLUME_MAX;
use crate::midi::to_project_ticks;

/// Collects warnings without repeats, in the order they first came up.
#[derive(Default)]
struct Warnings {
    lines: Vec<String>,
    seen: BTreeSet<String>,
}

impl Warnings {
    fn push(&mut self, line: String) {
        if self.seen.insert(line.clone()) {
            self.lines.push(line);
        }
    }
}

struct Converter<'a> {
    fl: &'a FlProject,
    folder: &'a Path,
    /// FL installs on this computer, for factory samples and SoundFonts.
    fl_roots: &'a [PathBuf],
    /// Factory samples that were not found, for bundled stand-ins.
    factory: Vec<FactorySample>,
    project: Project,
    warnings: Warnings,
    channels: HashMap<u16, ChannelId>,
    root_keys: HashMap<ChannelId, u8>,
    audio_channels: BTreeSet<u16>,
    patterns: BTreeMap<u16, PatternId>,
    /// Per insert: FL slot number and the effect made for it.
    slot_map: HashMap<usize, Vec<(usize, EffectSlotId)>>,
    /// The FL plugin each effect was made for, by its shown name.
    effect_plugins: HashMap<EffectSlotId, String>,
    /// Built-ins, for their display names in warnings and parameters.
    registry: Registry,
    /// Parameters of each built-in used so far.
    params: HashMap<ProcessorId, Vec<ParamDescriptor>>,
    missing: Vec<studio_core::SampleId>,
    /// FeatherDAW mixer track of each FL insert; `None` when it has no room.
    inserts: Vec<Option<MixerTrackIndex>>,
    /// Automation clip channels by FL channel number.
    automation_clips: HashMap<u16, AutomationId>,
    /// Sample rate of each audio clip channel's sample, when it was read.
    sample_rates: HashMap<ChannelId, u32>,
}

/// Converts `fl` into a new untitled project, and lists the factory samples
/// that were not found. Sample paths are looked up relative to `folder`,
/// the project file's folder, and factory paths in the FL installs at
/// `fl_roots`.
pub(crate) fn convert(
    fl: &FlProject,
    folder: &Path,
    stem: &str,
    fl_roots: &[PathBuf],
) -> (FlpImport, Vec<FactorySample>) {
    let mut project = Project::new_default();
    project.channels.clear();
    project.patterns.clear();
    project.playlist.tracks.clear();
    let mut converter = Converter {
        fl,
        folder,
        fl_roots,
        factory: Vec::new(),
        project,
        warnings: Warnings::default(),
        channels: HashMap::new(),
        root_keys: HashMap::new(),
        audio_channels: audio_channels(fl),
        patterns: BTreeMap::new(),
        slot_map: HashMap::new(),
        effect_plugins: HashMap::new(),
        registry: Registry::with_builtins(),
        params: HashMap::new(),
        missing: Vec::new(),
        inserts: Vec::new(),
        automation_clips: HashMap::new(),
        sample_rates: HashMap::new(),
    };
    for warning in &fl.warnings {
        converter.warnings.push(warning.clone());
    }
    converter.song(stem);
    converter.map_inserts();
    converter.channels();
    // Effects come before automation clips, which may drive their
    // parameters.
    converter.mixer();
    converter.automation_clips();
    converter.patterns();
    converter.playlist();
    let imported = FlpImport {
        project: converter.project,
        warnings: converter.warnings.lines,
        missing_samples: converter.missing,
    };
    (imported, converter.factory)
}

/// Channels that playlist items place as audio.
fn audio_channels(fl: &FlProject) -> BTreeSet<u16> {
    fl.items
        .iter()
        .filter(|item| item.track_rvidx <= last_track(fl.version))
        .filter(|item| item.item_index <= item.pattern_base)
        .map(|item| item.item_index)
        .collect()
}

fn last_track(version: FlVersion) -> u16 {
    let (major, minor, patch) = WIDE_PLAYLIST_VERSION;
    if version >= FlVersion(major, minor, patch) {
        WIDE_PLAYLIST_LAST
    } else {
        NARROW_PLAYLIST_LAST
    }
}

/// FL colors are 0x00BBGGRR.
fn color(value: u32) -> Rgb {
    let red = value & 0xff;
    let green = (value >> 8) & 0xff;
    let blue = (value >> 16) & 0xff;
    Rgb((red << 16) | (green << 8) | blue)
}

/// 0 to 255 with 128 in the middle, as 0.0 to 1.0 with 0.5 in the middle.
fn centred_unit(raw: u8) -> f32 {
    if raw <= NOTE_MOD_CENTRE {
        0.5 * f32::from(raw) / f32::from(NOTE_MOD_CENTRE)
    } else {
        0.5 + 0.5 * f32::from(raw - NOTE_MOD_CENTRE) / f32::from(NOTE_MOD_MAX - NOTE_MOD_CENTRE)
    }
}

pub(crate) fn mixer_gain(raw: i32) -> f32 {
    let ratio = (raw as f32 / MIXER_VOLUME_UNITY).max(0.0);
    ratio.powi(MIXER_VOLUME_EXPONENT).min(MIXER_VOLUME_MAX)
}

fn mapped(name: &str, table: &[(&str, &'static str)]) -> Option<&'static str> {
    table
        .iter()
        .find(|(fl, _)| fl.eq_ignore_ascii_case(name))
        .map(|(_, id)| *id)
}

/// The processor for an FL plugin, and whether it is a stand-in.
fn processor(names: &[&str], table: &[(&str, &'static str)]) -> (ProcessorConfig, bool) {
    match names.iter().find_map(|name| mapped(name, table)) {
        Some(id) => (ProcessorConfig::new(ProcessorId::new(id)), true),
        None => {
            let name = names.first().copied().unwrap_or_default();
            let id = format!("{PLACEHOLDER_PREFIX}{name}");
            (ProcessorConfig::new(ProcessorId::new(id)), false)
        }
    }
}

/// A builtin's display name, from its id.
fn builtin_name(registry: &Registry, id: &ProcessorId) -> String {
    registry
        .get(id)
        .map_or_else(|| id.to_string(), |factory| factory.info().name.clone())
}

/// FL writes paths with backslashes, often relative to its own data folder
/// or behind a `%FLStudio...%` placeholder. Factory paths are also looked
/// for in the FL installs at `fl_roots`.
fn find_sample(raw: &str, folder: &Path, fl_roots: &[PathBuf]) -> SampleLookup {
    let unified = raw.replace('\\', "/");
    let given = PathBuf::from(&unified);
    let relative: PathBuf = unified
        .split('/')
        .filter(|part| !part.is_empty() && !part.starts_with('%') && !part.ends_with(':'))
        .collect();
    let mut candidates = Vec::new();
    if given.is_absolute() {
        candidates.push(given.clone());
    }
    candidates.push(folder.join(&relative));
    if let Some(name) = relative.file_name() {
        candidates.push(folder.join(name));
    }
    if factory::is_factory(raw) {
        for root in fl_roots {
            candidates.push(root.join(&relative));
            candidates.push(root.join(FL_DATA_FOLDER).join(&relative));
        }
    }
    match candidates.iter().find(|path| path.is_file()) {
        Some(path) => SampleLookup {
            path: path.clone(),
            found: true,
        },
        None => SampleLookup {
            path: relative
                .file_name()
                .map_or_else(|| folder.join(&relative), |name| folder.join(name)),
            found: false,
        },
    }
}

impl Converter<'_> {
    fn ticks(&self, value: u32) -> Tick {
        to_project_ticks(u64::from(value), self.fl.ppq)
    }

    fn song(&mut self, stem: &str) {
        let fl = self.fl;
        if fl.ppq == 0 {
            self.warnings
                .push("The file has no PPQ; it was read as 96.".to_owned());
        }
        let tempo = fl.tempo.or_else(|| {
            fl.tempo_coarse
                .map(|coarse| f64::from(coarse) + f64::from(fl.tempo_fine.unwrap_or(0)) / 1000.0)
        });
        if let Some(tempo) = tempo {
            if (TEMPO_MIN..=TEMPO_MAX).contains(&tempo) {
                self.project.tempo = studio_core::Bpm(tempo);
            } else {
                self.warnings.push(format!(
                    "Tempo {tempo} BPM is outside {TEMPO_MIN} to {TEMPO_MAX}; it was clamped."
                ));
                self.project.tempo = studio_core::Bpm(tempo).clamped();
            }
        }
        if let (Some(numerator), Some(denominator)) = (fl.numerator, fl.beat) {
            let signature = TimeSignature {
                numerator,
                denominator,
            };
            if signature.is_valid() {
                self.project.time_signature = signature;
            }
        }
        let meta = &mut self.project.meta;
        meta.name = fl.title.clone().unwrap_or_else(|| stem.to_owned());
        meta.author = fl.artists.clone().unwrap_or_default();
        meta.info.title = fl.title.clone().unwrap_or_default();
        meta.info.genre = fl.genre.clone().unwrap_or_default();
        meta.info.text = fl.comments.clone().unwrap_or_default();
        if let Some(days) = fl.created_days {
            let seconds = (days - DELPHI_UNIX_EPOCH_DAYS) * SECONDS_PER_DAY;
            if seconds.is_finite() && seconds > 0.0 && seconds < u64::MAX as f64 {
                meta.created_unix_secs = seconds as u64;
            }
        }
    }

    fn channels(&mut self) {
        let fl = self.fl;
        let mut layers = Vec::new();
        for channel in &fl.channels {
            if self.project.channels.len() >= MAX_CHANNELS {
                self.warnings.push(format!(
                    "Only the first {MAX_CHANNELS} channels were imported."
                ));
                break;
            }
            if self.channels.contains_key(&channel.iid) {
                continue;
            }
            let name = channel_name(channel);
            if channel.kind == TYPE_AUTOMATION {
                // Made into an envelope once every channel exists.
                continue;
            }
            let id = self.project.allocate_channel_id();
            let kind = self.channel_kind(channel, &name);
            let mut built = Channel::sampler(id, name);
            built.kind = kind;
            if let Some(value) = channel.color {
                built.color = color(value);
            }
            if let Some(volume) = channel.volume {
                built.volume = (volume / CHANNEL_VOLUME_UNITY).clamp(0.0, CHANNEL_VOLUME_MAX);
            }
            if let Some(pan) = channel.pan {
                built.pan = ((pan - CHANNEL_PAN_CENTRE) / CHANNEL_PAN_CENTRE).clamp(-1.0, 1.0);
            }
            built.muted = channel.enabled == Some(false);
            built.mixer_track = self.channel_insert(channel, &built.name);
            if channel.kind == TYPE_LAYER {
                layers.push((id, channel.children.clone()));
            }
            let root = channel
                .root_note
                .and_then(|note| u8::try_from(note).ok())
                .filter(|note| *note <= studio_core::MIDI_KEY_MAX)
                .unwrap_or(studio_core::DEFAULT_ROOT_KEY);
            if let ChannelKind::Sampler { root_key, .. } = &mut built.kind {
                *root_key = root;
            }
            self.root_keys.insert(id, root);
            self.channels.insert(channel.iid, id);
            self.project.channels.push(built);
        }
        for (id, children) in layers {
            let children: Vec<ChannelId> = children
                .iter()
                .filter_map(|child| self.channels.get(child).copied())
                .filter(|child| *child != id)
                .take(MAX_LAYER_CHILDREN)
                .collect();
            if let Some(layer) = self.project.channels.iter_mut().find(|c| c.id == id) {
                layer.kind = ChannelKind::Layer { children };
            }
        }
    }

    fn channel_kind(&mut self, channel: &FlChannel, name: &str) -> ChannelKind {
        if channel.kind == TYPE_LAYER {
            return ChannelKind::Layer {
                children: Vec::new(),
            };
        }
        let sample = channel.sample.as_deref().map(|raw| self.sample(raw, name));
        if self.audio_channels.contains(&channel.iid)
            && let Some(sample) = sample
        {
            return ChannelKind::AudioClip { sample };
        }
        let plugin = channel
            .plugin
            .as_deref()
            .filter(|plugin| !plugin.is_empty() && channel.kind != TYPE_SAMPLER);
        match plugin {
            None => ChannelKind::Sampler {
                sample,
                root_key: studio_core::DEFAULT_ROOT_KEY,
            },
            Some(plugin) => {
                let names = match channel.name.as_deref() {
                    Some(display) if plugin == WRAPPER_NAME => vec![display],
                    _ => vec![plugin],
                };
                let (mut config, matched) = processor(&names, GENERATOR_MAP);
                let shown = names.first().copied().unwrap_or(plugin);
                if config.processor.as_str() == studio_plugin::builtin::ATLAS_ID {
                    self.soundfont(&mut config, shown, channel.data.as_deref());
                } else if matched {
                    let state = (plugin != WRAPPER_NAME)
                        .then_some(plugin)
                        .zip(channel.data.as_deref());
                    self.settings(&mut config, shown, state);
                } else {
                    self.warnings.push(format!(
                        "{shown} has no FeatherDAW match; channel \"{name}\" keeps a silent \
                         placeholder."
                    ));
                }
                ChannelKind::Instrument { processor: config }
            }
        }
    }

    fn sample(&mut self, raw: &str, channel: &str) -> studio_core::SampleId {
        let lookup = find_sample(raw, self.folder, self.fl_roots);
        if let Some(existing) = self
            .project
            .samples
            .iter()
            .find(|sample| sample.path == lookup.path)
        {
            return existing.id;
        }
        let id = self.project.allocate_sample_id();
        if !lookup.found {
            self.missing.push(id);
            if factory::is_factory(raw) {
                // Warned about once the library was searched.
                self.factory.push(FactorySample {
                    id,
                    channel: channel.to_owned(),
                    raw: raw.to_owned(),
                });
            } else {
                self.warnings.push(format!(
                    "Sample for \"{channel}\" not found: {raw}. Put it beside the .flp or in \
                     a library folder."
                ));
            }
        }
        self.project.samples.push(SampleRef {
            id,
            path: lookup.path,
            relative_path: None,
        });
        id
    }

    fn channel_insert(&mut self, channel: &FlChannel, name: &str) -> MixerTrackIndex {
        let Some(insert) = channel.insert.and_then(|insert| u16::try_from(insert).ok()) else {
            return MixerTrackIndex::MASTER;
        };
        match self.track(insert) {
            Some(track) => track,
            None => {
                self.warnings.push(format!(
                    "Channel \"{name}\" played through insert {insert}, which had no room in \
                     FeatherDAW's {} inserts, so it plays through master.",
                    MAX_MIXER_TRACKS - 1
                ));
                MixerTrackIndex::MASTER
            }
        }
    }

    /// The FeatherDAW mixer track of FL insert `insert`.
    fn track(&self, insert: u16) -> Option<MixerTrackIndex> {
        self.inserts.get(usize::from(insert)).copied().flatten()
    }

    /// Gives each FL insert a FeatherDAW mixer track. Inserts up to the
    /// last FeatherDAW one keep their number. Higher inserts that are used
    /// (a channel plays through them, they hold effects or a name, or
    /// automation drives them) move to the lowest unused tracks while there
    /// is room.
    fn map_inserts(&mut self) {
        let fl = self.fl;
        let count = self.project.mixer.tracks.len();
        let total = fl.inserts.len().max(count);
        let mut used = BTreeSet::new();
        used.insert(0usize);
        for channel in &fl.channels {
            if let Some(insert) = channel
                .insert
                .and_then(|insert| usize::try_from(insert).ok())
            {
                used.insert(insert);
            }
        }
        for (index, insert) in fl.inserts.iter().enumerate() {
            if !insert.slots.is_empty() || insert.name.is_some() {
                used.insert(index);
            }
        }
        for link in &fl.links {
            match fl_automation::target(link.target) {
                FlTarget::Mixer { insert, .. } | FlTarget::Slot { insert, .. } => {
                    used.insert(usize::from(insert));
                }
                FlTarget::Send { insert, to } => {
                    used.extend([usize::from(insert), usize::from(to)]);
                }
                _ => {}
            }
        }
        // Routes alone do not count: FL 9 routes every insert to its four
        // send tracks.
        let mut map: Vec<Option<MixerTrackIndex>> = (0..total)
            .map(|index| {
                (index < count)
                    .then(|| u16::try_from(index).ok().map(MixerTrackIndex))
                    .flatten()
            })
            .collect();
        let mut free = (1..count).filter(|index| !used.contains(index));
        let mut moved = Vec::new();
        let mut dropped = Vec::new();
        for index in used.iter().copied().filter(|index| *index >= count) {
            match free.next() {
                Some(track) => {
                    let track = MixerTrackIndex(u16::try_from(track).unwrap_or(0));
                    // The unused insert there gives its track up.
                    map[usize::from(track.0)] = None;
                    if let Some(slot) = map.get_mut(index) {
                        *slot = Some(track);
                    }
                    moved.push(format!("{index} to {}", track.0));
                }
                None => dropped.push(index.to_string()),
            }
        }
        if !moved.is_empty() {
            self.warnings.push(format!(
                "FeatherDAW has {} inserts; FL inserts were moved to unused ones: {}.",
                count - 1,
                moved.join(", ")
            ));
        }
        if !dropped.is_empty() {
            self.warnings.push(format!(
                "FeatherDAW has {} inserts and none were free for FL inserts {}; what played \
                 through them plays through master.",
                count - 1,
                dropped.join(", ")
            ));
        }
        self.inserts = map;
    }

    /// Sets a stand-in's parameters from the FL plugin's saved state, and
    /// says what did not carry over. `state` is the FL plugin's internal
    /// name and its data, when it has both.
    fn settings(
        &mut self,
        config: &mut ProcessorConfig,
        shown: &str,
        state: Option<(&str, &[u8])>,
    ) {
        let builtin = builtin_name(&self.registry, &config.processor);
        let bpm = self.project.tempo.0;
        let decoded = state.map_or(Decoded::Undocumented, |(plugin, data)| {
            plugins::decode(plugin, data, bpm)
        });
        let Decoded::Read { values, skipped } = decoded else {
            let why = if decoded == Decoded::Unreadable {
                "its saved settings are in a layout FeatherDAW does not read"
            } else {
                "its settings were not carried over"
            };
            self.warnings.push(format!(
                "{shown} was replaced by FeatherDAW's {builtin}; {why}."
            ));
            return;
        };
        let descriptors = self.descriptors(&config.processor);
        let mut unmatched = Vec::new();
        for (name, value) in values {
            match descriptors.iter().find(|param| param.name == name) {
                Some(param) if value.is_finite() => {
                    config.state.set_param(param.id, Some(param.clamp(value)));
                }
                Some(_) => {}
                None => unmatched.push(name),
            }
        }
        let mut line = format!("{shown} was replaced by FeatherDAW's {builtin} with its settings");
        if let Some(skipped) = skipped {
            line.push_str(&format!(", except its {skipped}"));
        }
        if !unmatched.is_empty() {
            line.push_str(&format!("; {} had no match", unmatched.join(", ")));
        }
        line.push('.');
        self.warnings.push(line);
    }

    /// Points Atlas, standing in for FL's SoundFont player, at the same
    /// `.sf2`. One that is not on this computer becomes the built-in patch
    /// closest to its name.
    fn soundfont(&mut self, config: &mut ProcessorConfig, shown: &str, data: Option<&[u8]>) {
        use studio_plugin::builtin::{AtlasPatch, AtlasState};
        let raw = data.and_then(plugins::soundfont_path);
        let lookup = raw
            .as_deref()
            .map(|raw| find_sample(raw, self.folder, self.fl_roots));
        let mut state = AtlasState::default();
        let line = match (&raw, lookup) {
            (Some(raw), Some(lookup)) if lookup.found => {
                let file = factory::file_stem(raw).to_owned();
                state.layers[0] = Some(AtlasPatch::File {
                    path: lookup.path,
                    preset: 0,
                });
                format!(
                    "{shown} was replaced by FeatherDAW's Atlas playing {file}; it plays the \
                     SoundFont's first preset, and its other settings were not carried over."
                )
            }
            (Some(raw), _) => {
                let patch = factory::stand_in(factory::file_stem(raw), SOUNDFONT_STAND_INS);
                if let Some(name) = patch {
                    state.layers[0] = Some(AtlasPatch::Builtin {
                        name: name.to_owned(),
                    });
                }
                let label = state.layers[0]
                    .as_ref()
                    .map_or_else(String::new, AtlasPatch::label);
                format!(
                    "{shown} was replaced by FeatherDAW's Atlas; its SoundFont was not found \
                     ({raw}), so it plays Atlas's \"{label}\" patch."
                )
            }
            (None, _) => format!(
                "{shown} was replaced by FeatherDAW's Atlas; its SoundFont could not be read, \
                 so it plays Atlas's default patch."
            ),
        };
        config.state.blob = state.to_blob();
        self.warnings.push(line);
    }

    /// The parameters of built-in `processor`.
    fn descriptors(&mut self, processor: &ProcessorId) -> &[ParamDescriptor] {
        self.params.entry(processor.clone()).or_insert_with(|| {
            self.registry
                .get(processor)
                .and_then(|factory| factory.create(&Default::default()).ok())
                .map(|instance| instance.controller.params().to_vec())
                .unwrap_or_default()
        })
    }

    /// Automation clip channels become envelopes driving their first
    /// target FeatherDAW can automate.
    fn automation_clips(&mut self) {
        let fl = self.fl;
        for channel in fl.channels.iter().filter(|c| c.kind == TYPE_AUTOMATION) {
            let name = channel_name(channel);
            let Some(points) = &channel.automation else {
                self.warnings.push(format!(
                    "Automation clip \"{name}\" was not imported: its points could not be read."
                ));
                continue;
            };
            let mut unsupported = Vec::new();
            let mut found = None;
            for link in fl.links.iter().filter(|link| link.clip == channel.iid) {
                match self.automation_target(fl_automation::target(link.target)) {
                    Ok(resolved) if found.is_none() => found = Some(resolved),
                    Ok(_) => {
                        self.warnings.push(format!(
                            "Automation clip \"{name}\" drives more than one setting; only \
                             the first was kept."
                        ));
                    }
                    Err(what) => unsupported.push(what),
                }
            }
            let Some((resolved, mapping)) = found else {
                let why = unsupported
                    .first()
                    .map_or("it drives nothing".to_owned(), |what| {
                        format!("FeatherDAW cannot automate {what}")
                    });
                self.warnings.push(format!(
                    "Automation clip \"{name}\" was not imported: {why}."
                ));
                continue;
            };
            if !unsupported.is_empty() {
                self.warnings.push(format!(
                    "Automation clip \"{name}\" also drives {}, which FeatherDAW cannot \
                     automate; it keeps its first other target.",
                    unsupported.join(", ")
                ));
            }
            let points = clip_points(points, &mapping);
            let id = self.project.allocate_automation_id();
            self.project.automation.push(Automation {
                id,
                name,
                color: channel.color.map_or(DEFAULT_AUTOMATION_COLOR, color),
                target: resolved,
                points,
                pattern: None,
            });
            self.automation_clips.insert(channel.iid, id);
        }
    }

    /// The FeatherDAW target of an FL one and how its values convert, or
    /// what FeatherDAW cannot automate, for the warning.
    fn automation_target(
        &mut self,
        target: FlTarget,
    ) -> Result<(AutomationTarget, ClipMapping), String> {
        let not_imported = || "settings that were not imported".to_owned();
        let resolved = match target {
            FlTarget::Channel { channel, param } => AutomationTarget::Channel {
                channel: *self.channels.get(&channel).ok_or_else(not_imported)?,
                param,
            },
            FlTarget::Mixer { insert, param } => AutomationTarget::MixerTrack {
                track: self.track(insert).ok_or_else(not_imported)?,
                param,
            },
            FlTarget::Send { insert, to } => {
                let track = self.track(insert).ok_or_else(not_imported)?;
                let to = self.track(to).ok_or_else(not_imported)?;
                // The main route became the output, not a send.
                self.project
                    .mixer_track(track)
                    .filter(|strip| strip.sends.iter().any(|send| send.to == to))
                    .ok_or_else(|| "the level of an insert's main output route".to_owned())?;
                AutomationTarget::SendLevel { track, to }
            }
            FlTarget::Slot {
                insert,
                slot,
                param,
            } => AutomationTarget::EffectSlot {
                slot: self
                    .slot_map
                    .get(&usize::from(insert))
                    .and_then(|slots| slots.iter().find(|(at, _)| *at == usize::from(slot)))
                    .map(|(_, id)| *id)
                    .ok_or_else(not_imported)?,
                param,
            },
            FlTarget::Tempo => AutomationTarget::Tempo,
            FlTarget::Plugin { owner, index } => return self.plugin_target(owner, index),
            FlTarget::Unsupported(what) => return Err(what.to_owned()),
        };
        let scale = automation_scale(resolved, None).ok_or_else(not_imported)?;
        Ok((resolved, ClipMapping::Fl { target, scale }))
    }

    /// A plugin parameter target, when its plugin became a built-in whose
    /// parameter is known.
    fn plugin_target(
        &mut self,
        owner: FlPluginOwner,
        index: u16,
    ) -> Result<(AutomationTarget, ClipMapping), String> {
        let (key, plugin, processor) = match owner {
            FlPluginOwner::Channel(number) => {
                let channel = self
                    .fl
                    .channels
                    .iter()
                    .find(|channel| channel.iid == number);
                let plugin = channel
                    .and_then(|channel| channel.plugin.clone())
                    .unwrap_or_default();
                let imported = self.channels.get(&number).and_then(|id| {
                    self.project
                        .channels
                        .iter()
                        .find(|channel| channel.id == *id)
                        .and_then(|channel| Some((*id, channel.processor()?.processor.clone())))
                });
                let (id, processor) = imported.ok_or_else(|| plugin_params(&plugin))?;
                (ProcessorKey::Channel(id), plugin, processor)
            }
            FlPluginOwner::Slot { insert, slot } => {
                let effect = self
                    .slot_map
                    .get(&usize::from(insert))
                    .and_then(|slots| slots.iter().find(|(at, _)| *at == usize::from(slot)))
                    .map(|(_, id)| *id)
                    .ok_or_else(|| plugin_params(""))?;
                let plugin = self
                    .effect_plugins
                    .get(&effect)
                    .cloned()
                    .unwrap_or_default();
                let processor = self
                    .project
                    .mixer
                    .tracks
                    .iter()
                    .flat_map(|track| &track.effects)
                    .find(|slot| slot.id == effect)
                    .map(|slot| slot.processor.processor.clone())
                    .ok_or_else(|| plugin_params(&plugin))?;
                (ProcessorKey::Effect(effect), plugin, processor)
            }
        };
        let link =
            plugins::automated(&plugin, index).ok_or_else(|| plugin_param(&plugin, index))?;
        let descriptor = self
            .descriptors(&processor)
            .iter()
            .find(|param| param.name == link.param)
            .cloned()
            .ok_or_else(|| plugin_param(&plugin, index))?;
        let resolved = AutomationTarget::Processor {
            owner: key,
            param: descriptor.id,
        };
        let scale =
            automation_scale(resolved, Some(&descriptor)).ok_or_else(|| plugin_params(&plugin))?;
        Ok((resolved, ClipMapping::Plugin { link, scale }))
    }

    /// A pattern's control points become envelopes the pattern owns, one per
    /// channel setting, each value held until the next. They play wherever
    /// the pattern plays.
    fn pattern_controls(&mut self, owner: PatternId, pattern: &str, controls: &[FlControl]) {
        let mut lanes: BTreeMap<(u16, u16), Vec<&FlControl>> = BTreeMap::new();
        let mut skipped = 0usize;
        for control in controls {
            if fl_automation::control_param(control.param).is_some()
                && self.channels.contains_key(&control.channel)
            {
                lanes
                    .entry((control.channel, control.param))
                    .or_default()
                    .push(control);
            } else {
                skipped += 1;
            }
        }
        if skipped > 0 {
            self.warnings.push(format!(
                "{skipped} pattern control points were dropped: FeatherDAW automates only \
                 channel volume, pan and pitch of imported channels."
            ));
        }
        for ((fl_channel, setting), mut points) in lanes {
            let (Some(channel), Some(param)) = (
                self.channels.get(&fl_channel).copied(),
                fl_automation::control_param(setting),
            ) else {
                continue;
            };
            points.sort_by_key(|control| control.position);
            let target = AutomationTarget::Channel { channel, param };
            let Some(scale) = automation_scale(target, None) else {
                continue;
            };
            let built = points
                .iter()
                .map(|control| {
                    let plain = fl_automation::channel_plain(param, f64::from(control.value));
                    AutomationPoint {
                        time: self.ticks(control.position),
                        value: (scale.to_normalized(plain) as f32).clamp(0.0, 1.0),
                        shape: CurveShape::Hold,
                        tension: 0.0,
                    }
                })
                .collect();
            let channel_name = self
                .project
                .channels
                .iter()
                .find(|candidate| candidate.id == channel)
                .map_or_else(String::new, |candidate| candidate.name.clone());
            let setting_name = match param {
                ChannelAutomation::Volume => "volume",
                ChannelAutomation::Pan => "pan",
                ChannelAutomation::Pitch => "pitch",
            };
            let id = self.project.allocate_automation_id();
            self.project.automation.push(Automation {
                id,
                name: format!("{pattern} {channel_name} {setting_name}"),
                color: DEFAULT_AUTOMATION_COLOR,
                target,
                points: built,
                pattern: Some(owner),
            });
        }
    }

    fn patterns(&mut self) {
        let fl = self.fl;
        let mut detuned_unplayed = 0usize;
        let mut orphans = 0usize;
        for (number, source) in &fl.patterns {
            let id = self.project.allocate_pattern_id();
            let mut pattern = Pattern::numbered(id, usize::from(*number));
            if let Some(name) = &source.name {
                pattern.name = name.clone();
            }
            if let Some(value) = source.color {
                pattern.color = color(value);
            }
            pattern.length = PatternLength::Auto;
            let mut lanes: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
            for note in &source.notes {
                let Some(channel) = self.channels.get(&note.channel).copied() else {
                    orphans += 1;
                    continue;
                };
                if note.fine_pitch != NOTE_FINE_PITCH_CENTRE && !self.follows_fine_pitch(channel) {
                    detuned_unplayed += 1;
                }
                let built = self.note(note);
                lanes.entry(channel).or_default().push(built);
            }
            self.steps(source, &mut lanes);
            pattern.lanes = lanes
                .into_iter()
                .map(|(channel, mut notes)| {
                    notes.sort_by_key(|note| (note.start, note.id));
                    PatternLane { channel, notes }
                })
                .collect();
            self.patterns.insert(*number, id);
            let name = pattern.name.clone();
            self.project.patterns.push(pattern);
            if !source.controls.is_empty() {
                self.pattern_controls(id, &name, &source.controls);
            }
        }
        if detuned_unplayed > 0 {
            self.warnings.push(format!(
                "{detuned_unplayed} notes with fine pitch are on channels whose plugin is not \
                 built in; the fine pitch is kept, but those plugins play the note's key."
            ));
        }
        if orphans > 0 {
            self.warnings.push(format!(
                "{orphans} notes were dropped: their channel was not imported."
            ));
        }
    }

    /// Whether a channel plays a note's fine pitch: samplers and built-in
    /// instruments do, and layers pass it on to their children.
    fn follows_fine_pitch(&self, channel: ChannelId) -> bool {
        self.project
            .channels
            .iter()
            .find(|candidate| candidate.id == channel)
            .is_some_and(|candidate| match &candidate.kind {
                ChannelKind::Sampler { .. } | ChannelKind::Layer { .. } => true,
                ChannelKind::Instrument { processor } => {
                    processor.processor.as_str().starts_with(BUILTIN_PREFIX)
                }
                ChannelKind::AudioClip { .. } => false,
            })
    }

    fn note(&mut self, note: &FlNote) -> Note {
        let key = u8::try_from(note.key)
            .ok()
            .filter(|key| *key <= studio_core::MIDI_KEY_MAX);
        if key.is_none() {
            self.warnings
                .push("Notes above MIDI key 127 were moved to key 127.".to_owned());
        }
        let length = self.ticks(note.length).max(Tick(1));
        Note {
            id: self.project.allocate_note_id(),
            start: self.ticks(note.position),
            length,
            key: key.unwrap_or(studio_core::MIDI_KEY_MAX),
            velocity: (f32::from(note.velocity) / NOTE_LEVEL_FULL).clamp(0.0, 1.0),
            pan: ((f32::from(note.pan) - NOTE_PAN_CENTRE) / NOTE_PAN_CENTRE).clamp(-1.0, 1.0),
            muted: false,
            expr: NoteExpression {
                release: (f32::from(note.release) / NOTE_LEVEL_FULL).clamp(0.0, 1.0),
                mod_x: centred_unit(note.mod_x),
                mod_y: centred_unit(note.mod_y),
                glide: if note.flags & NOTE_FLAG_SLIDE != 0 {
                    Glide::Slide
                } else {
                    Glide::Off
                },
                color: NoteColor::new(note.color),
                fine_pitch: (f32::from(note.fine_pitch) - f32::from(NOTE_FINE_PITCH_CENTRE))
                    .clamp(-NOTE_FINE_PITCH_MAX, NOTE_FINE_PITCH_MAX),
                group: (note.group != 0).then_some(u32::from(note.group)),
                accent: false,
                curves: None,
            },
        }
    }

    /// Step-sequencer steps become one-step notes at the channel's root key.
    fn steps(&mut self, source: &FlPattern, lanes: &mut BTreeMap<ChannelId, Vec<Note>>) {
        let step = u64::from(PPQ / STEPS_PER_BEAT);
        for (fl_channel, number) in &source.steps {
            let Some(channel) = self.channels.get(fl_channel).copied() else {
                continue;
            };
            let key = self
                .root_keys
                .get(&channel)
                .copied()
                .unwrap_or(studio_core::DEFAULT_ROOT_KEY);
            let start = Tick(u64::from(*number) * step);
            let notes = lanes.entry(channel).or_default();
            if notes
                .iter()
                .any(|note| note.start == start && note.key == key)
            {
                continue;
            }
            let id = self.project.allocate_note_id();
            notes.push(Note {
                id,
                start,
                length: Tick(step),
                key,
                velocity: STEP_VELOCITY / NOTE_LEVEL_FULL,
                pan: 0.0,
                muted: false,
                expr: NoteExpression::default(),
            });
        }
    }

    fn playlist(&mut self) {
        let fl = self.fl;
        let last = last_track(fl.version);
        // Regular tracks keep their row; FL 9 pattern block rows each get a
        // track after them, named after the pattern.
        let used_rows = fl
            .items
            .iter()
            .filter(|item| item.track_rvidx <= last)
            .map(|item| last - item.track_rvidx)
            .chain(fl.track_names.keys().copied())
            .max();
        let regular = used_rows.map_or(0, |row| usize::from(row) + 1);
        let blocks: BTreeSet<u16> = fl
            .items
            .iter()
            .filter(|item| item.track_rvidx > last)
            .filter_map(|item| BLOCK_ROW_BASE.checked_sub(item.track_rvidx))
            .collect();
        let mut rows = HashMap::new();
        for row in 0..regular {
            let id = self.project.allocate_playlist_track_id();
            let mut track = PlaylistTrack::numbered(id, row + 1);
            if let Some(name) = u16::try_from(row)
                .ok()
                .and_then(|row| fl.track_names.get(&row))
            {
                track.name = name.clone();
            }
            self.project.playlist.tracks.push(track);
            rows.insert(Row::Track(row), id);
        }
        for pattern in &blocks {
            let id = self.project.allocate_playlist_track_id();
            let number = self.project.playlist.tracks.len() + 1;
            let mut track = PlaylistTrack::numbered(id, number);
            if let Some(source) = self.patterns.get(pattern).and_then(|pattern| {
                self.project
                    .patterns
                    .iter()
                    .find(|candidate| candidate.id == *pattern)
            }) {
                track.name = source.name.clone();
            }
            self.project.playlist.tracks.push(track);
            rows.insert(Row::Block(*pattern), id);
        }
        while self.project.playlist.tracks.len() < DEFAULT_PLAYLIST_TRACKS {
            let id = self.project.allocate_playlist_track_id();
            let number = self.project.playlist.tracks.len() + 1;
            self.project
                .playlist
                .tracks
                .push(PlaylistTrack::numbered(id, number));
        }
        let mut skipped = 0usize;
        for item in &fl.items {
            match self.clip(item, last, &rows) {
                Some(clip) => self.project.playlist.clips.push(clip),
                None => skipped += 1,
            }
        }
        self.project
            .playlist
            .clips
            .sort_by_key(|clip| (clip.start, clip.id));
        if skipped > 0 {
            self.warnings.push(format!(
                "{skipped} playlist clips were not imported: what they play was not imported."
            ));
        }
        if fl.arrangements > 1 {
            let later: Vec<String> = fl
                .arrangement_names
                .iter()
                .enumerate()
                .skip(1)
                .map(|(index, name)| {
                    name.clone()
                        .unwrap_or_else(|| format!("Arrangement {}", index + 1))
                })
                .collect();
            self.warnings.push(format!(
                "Only the first of {} arrangements was imported; not imported: {}.",
                fl.arrangements,
                later.join(", ")
            ));
        }
    }

    fn clip(
        &mut self,
        item: &FlItem,
        last: u16,
        rows: &HashMap<Row, studio_core::PlaylistTrackId>,
    ) -> Option<Clip> {
        let (row, source) = if item.track_rvidx > last {
            let pattern = BLOCK_ROW_BASE.checked_sub(item.track_rvidx)?;
            (Row::Block(pattern), Source::Pattern(pattern))
        } else {
            let row = usize::from(last - item.track_rvidx);
            let source = if item.item_index > item.pattern_base {
                Source::Pattern(item.item_index - item.pattern_base)
            } else {
                Source::Channel(item.item_index)
            };
            (Row::Track(row), source)
        };
        let track = *rows.get(&row)?;
        let source = match source {
            Source::Pattern(number) => ClipSource::Pattern {
                pattern: *self.patterns.get(&number)?,
                offset: tick_offset(item.start_offset)
                    .map_or(Tick::ZERO, |ticks| self.ticks(ticks)),
            },
            Source::Channel(fl_channel) => {
                if let Some(automation) = self.automation_clips.get(&fl_channel).copied() {
                    ClipSource::Automation {
                        automation,
                        offset: float_offset(item.start_offset).map_or(Tick::ZERO, beats_to_ticks),
                    }
                } else {
                    let channel = *self.channels.get(&fl_channel)?;
                    let audio = self.project.channels.iter().any(|candidate| {
                        candidate.id == channel
                            && matches!(candidate.kind, ChannelKind::AudioClip { .. })
                    });
                    if !audio {
                        return None;
                    }
                    let offset_frames = float_offset(item.start_offset)
                        .map_or(0, |ms| self.audio_frames(channel, ms));
                    ClipSource::Audio {
                        channel,
                        offset_frames,
                        audio: Default::default(),
                    }
                }
            }
        };
        Some(Clip {
            id: self.project.allocate_clip_id(),
            track,
            start: self.ticks(item.position),
            length: self.ticks(item.length).max(Tick(1)),
            source,
            muted: item.flags & ITEM_FLAG_MUTED != 0,
        })
    }

    /// Frames into an audio clip channel's sample for an FL offset in
    /// milliseconds.
    fn audio_frames(&mut self, channel: ChannelId, ms: f64) -> u64 {
        let rate = match self.sample_rates.get(&channel) {
            Some(rate) => *rate,
            None => {
                let path = self.project.channels.iter().find_map(|candidate| {
                    match (candidate.id == channel, &candidate.kind) {
                        (true, ChannelKind::AudioClip { sample }) => self
                            .project
                            .samples
                            .iter()
                            .find(|reference| reference.id == *sample)
                            .map(|reference| reference.path.clone()),
                        _ => None,
                    }
                });
                let rate = path
                    .and_then(|path| studio_media::probe_info(&path).ok())
                    .map_or(FALLBACK_SAMPLE_RATE, |info| info.sample_rate);
                self.sample_rates.insert(channel, rate);
                rate
            }
        };
        (ms / MS_PER_SECOND * f64::from(rate)).round() as u64
    }

    fn mixer(&mut self) {
        let fl = self.fl;
        for (index, insert) in fl.inserts.iter().enumerate() {
            let Some(track) = self.inserts.get(index).copied().flatten() else {
                continue;
            };
            self.insert(index, usize::from(track.0), insert);
        }
        for param in &fl.params {
            self.param(param);
        }
    }

    fn insert(&mut self, index: usize, track_index: usize, insert: &FlInsert) {
        let mut slots: Vec<_> = insert.slots.iter().enumerate().collect();
        slots.sort_by_key(|(order, slot)| {
            slot.index.or(slot.wrapper_slot).map_or(*order, usize::from)
        });
        let mut effects = Vec::new();
        for (order, slot) in slots {
            let internal = slot.internal.as_deref().unwrap_or_default();
            let names: Vec<&str> = if internal == WRAPPER_NAME || internal.is_empty() {
                slot.name.as_deref().into_iter().collect()
            } else {
                [Some(internal), slot.name.as_deref()]
                    .into_iter()
                    .flatten()
                    .collect()
            };
            let Some(shown) = names.first().copied() else {
                continue;
            };
            if effects.len() >= MAX_EFFECT_SLOTS {
                self.warnings.push(format!(
                    "Only {MAX_EFFECT_SLOTS} effects per insert were imported."
                ));
                break;
            }
            let (mut config, matched) = processor(&names, EFFECT_MAP);
            if matched {
                let state = (internal != WRAPPER_NAME && !internal.is_empty())
                    .then_some(internal)
                    .zip(slot.data.as_deref());
                self.settings(&mut config, shown, state);
            } else {
                self.warnings.push(format!(
                    "{shown} has no FeatherDAW match; its mixer slot keeps a silent placeholder."
                ));
            }
            let id = self.project.allocate_effect_slot_id();
            self.effect_plugins.insert(id, shown.to_owned());
            let mut effect = EffectSlot::new(id, config);
            if !matched {
                effect.name = Some(shown.to_owned());
            }
            let fl_slot = slot.index.or(slot.wrapper_slot).map_or(order, usize::from);
            effects.push((fl_slot, effect));
        }
        self.slot_map.insert(
            index,
            effects
                .iter()
                .map(|(slot, effect)| (*slot, effect.id))
                .collect(),
        );
        let targets: Vec<usize> = insert
            .routes
            .iter()
            .enumerate()
            .filter(|(target, routed)| **routed && *target != index)
            .filter_map(|(target, _)| u16::try_from(target).ok())
            .filter_map(|target| self.track(target))
            .map(|track| usize::from(track.0))
            .filter(|target| *target != track_index)
            .collect();
        let track = &mut self.project.mixer.tracks[track_index];
        if let Some(name) = &insert.name {
            track.name = name.clone();
        }
        if let Some(value) = insert.color {
            track.color = color(value);
        }
        track.effects = effects.into_iter().map(|(_, effect)| effect).collect();
        if track_index == 0 {
            return;
        }
        let Some(first) = targets.first().copied() else {
            return;
        };
        let main = if targets.contains(&0) { 0 } else { first };
        track.route_to = MixerTrackIndex(u16::try_from(main).unwrap_or(0));
        track.sends = targets
            .iter()
            .filter(|target| **target != main)
            .take(MAX_MIXER_SENDS)
            .filter_map(|target| u16::try_from(*target).ok())
            .map(|target| MixerSend::audio(MixerTrackIndex(target), 1.0))
            .collect();
    }

    fn param(&mut self, param: &FlParam) {
        let index = usize::from(param.insert);
        let effect = self.slot_map.get(&index).and_then(|slots| {
            slots
                .iter()
                .find(|(slot, _)| *slot == usize::from(param.slot))
                .map(|(_, id)| *id)
        });
        let Some(track_index) = self.track(param.insert) else {
            return;
        };
        let send_target = (PARAM_ROUTE_FIRST..=PARAM_ROUTE_LAST)
            .contains(&param.id)
            .then(|| self.track(u16::from(param.id - PARAM_ROUTE_FIRST)))
            .flatten();
        let Some(track) = self
            .project
            .mixer
            .tracks
            .get_mut(usize::from(track_index.0))
        else {
            return;
        };
        match param.id {
            PARAM_VOLUME => track.volume = mixer_gain(param.value),
            PARAM_PAN => {
                track.pan = (param.value as f32 / MIXER_PAN_RANGE).clamp(-1.0, 1.0);
            }
            PARAM_SLOT_ENABLED | PARAM_SLOT_MIX => {
                let Some(effect) = effect else {
                    return;
                };
                let Some(slot) = track.effects.iter_mut().find(|slot| slot.id == effect) else {
                    return;
                };
                if param.id == PARAM_SLOT_ENABLED {
                    slot.enabled = param.value != 0;
                } else {
                    slot.mix = (param.value as f32 / MIXER_LEVEL_FULL).clamp(0.0, 1.0);
                }
            }
            PARAM_ROUTE_FIRST..=PARAM_ROUTE_LAST => {
                let Some(target) = send_target else {
                    return;
                };
                let level = (param.value as f32 / MIXER_LEVEL_FULL)
                    .clamp(0.0, studio_core::MIXER_SEND_LEVEL_MAX);
                if let Some(send) = track.sends.iter_mut().find(|send| send.to == target) {
                    send.level = level;
                }
            }
            _ => {}
        }
    }
}

/// Where a playlist item sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Row {
    /// A regular playlist track, from the top.
    Track(usize),
    /// An FL 9 pattern block row, by pattern number.
    Block(u16),
}

/// What a playlist item plays.
enum Source {
    Pattern(u16),
    Channel(u16),
}

/// How an automation clip's levels become envelope values.
enum ClipMapping {
    /// A channel, mixer or song setting.
    Fl {
        target: FlTarget,
        scale: AutomationScale,
    },
    /// A built-in's parameter standing in for an FL plugin's.
    Plugin {
        link: &'static AutomatedParam,
        scale: AutomationScale,
    },
}

/// An FL automation clip's points as envelope points.
fn clip_points(points: &[FlAutoPoint], mapping: &ClipMapping) -> Vec<AutomationPoint> {
    let mut built: Vec<AutomationPoint> = points
        .iter()
        .filter_map(|point| {
            let (plain, scale) = match mapping {
                ClipMapping::Fl { target, scale } => {
                    (fl_automation::clip_plain(*target, point.value)?, scale)
                }
                ClipMapping::Plugin { link, scale } => (link.plain(point.value)?, scale),
            };
            let value = scale.to_normalized(plain) as f32;
            Some(AutomationPoint {
                time: beats_to_ticks(point.beats),
                value: value.clamp(0.0, 1.0),
                shape: fl_automation::shape(point.mode),
                tension: point.tension.clamp(-1.0, 1.0),
            })
        })
        .collect();
    built.sort_by_key(|point| point.time);
    built
}

/// What an unmapped plugin's parameters are called in warnings.
fn plugin_params(plugin: &str) -> String {
    if plugin.is_empty() {
        "plugin parameters".to_owned()
    } else {
        format!("parameters of {plugin}")
    }
}

/// What an unmapped plugin parameter is called in warnings.
fn plugin_param(plugin: &str, index: u16) -> String {
    if plugin.is_empty() {
        format!("plugin parameter {index}")
    } else {
        format!("parameter {index} of {plugin}")
    }
}

/// FL beats as project ticks.
fn beats_to_ticks(beats: f64) -> Tick {
    if beats.is_finite() && beats > 0.0 {
        Tick((beats * f64::from(PPQ)).round() as u64)
    } else {
        Tick::ZERO
    }
}

/// A pattern clip's start offset in file ticks. FL writes all ones, or the
/// float -1, for none.
fn tick_offset(raw: u32) -> Option<u32> {
    (raw != u32::MAX && raw != (-1.0f32).to_bits() && raw > 0).then_some(raw)
}

/// An audio or automation clip's start offset; -1 is none.
fn float_offset(raw: u32) -> Option<f64> {
    let value = f32::from_bits(raw);
    (value.is_finite() && value > 0.0).then_some(f64::from(value))
}

/// The name FL shows for a channel.
fn channel_name(channel: &FlChannel) -> String {
    channel
        .name
        .clone()
        .or_else(|| channel.old_name.clone())
        .or_else(|| channel.plugin.clone().filter(|plugin| !plugin.is_empty()))
        .or_else(|| {
            channel.sample.as_deref().and_then(|sample| {
                sample.rsplit(['\\', '/']).next().map(|name| {
                    name.rsplit_once('.')
                        .map_or(name, |(stem, _)| stem)
                        .to_owned()
                })
            })
        })
        .unwrap_or_else(|| format!("Channel {}", u32::from(channel.iid) + 1))
}
