//! Building a FeatherDAW project from what was read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use studio_core::{
    CHANNEL_VOLUME_MAX, Channel, ChannelId, ChannelKind, Clip, ClipSource, DEFAULT_PLAYLIST_TRACKS,
    EffectSlot, EffectSlotId, Glide, MAX_CHANNELS, MAX_EFFECT_SLOTS, MAX_LAYER_CHILDREN,
    MAX_MIXER_SENDS, MAX_MIXER_TRACKS, MixerSend, MixerTrackIndex, Note, NoteColor, NoteExpression,
    PPQ, Pattern, PatternId, PatternLane, PatternLength, PlaylistTrack, Project, Rgb,
    STEPS_PER_BEAT, SampleRef, TEMPO_MAX, TEMPO_MIN, Tick, TimeSignature,
};
use studio_plugin::{ProcessorConfig, ProcessorId, Registry};

use super::config::*;
use super::types::{
    FlChannel, FlInsert, FlItem, FlNote, FlParam, FlPattern, FlProject, FlVersion, FlpImport,
    SampleLookup,
};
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
    project: Project,
    warnings: Warnings,
    channels: HashMap<u16, ChannelId>,
    root_keys: HashMap<ChannelId, u8>,
    audio_channels: BTreeSet<u16>,
    patterns: BTreeMap<u16, PatternId>,
    /// Per insert: FL slot number and the effect made for it.
    slot_map: HashMap<usize, Vec<(usize, EffectSlotId)>>,
    /// Built-ins, for their display names in warnings.
    registry: Registry,
    missing: Vec<studio_core::SampleId>,
}

/// Converts `fl` into a new untitled project. Sample paths are looked up
/// relative to `folder`, the project file's folder.
pub(crate) fn convert(fl: &FlProject, folder: &Path, stem: &str) -> FlpImport {
    let mut project = Project::new_default();
    project.channels.clear();
    project.patterns.clear();
    project.playlist.tracks.clear();
    let mut converter = Converter {
        fl,
        folder,
        project,
        warnings: Warnings::default(),
        channels: HashMap::new(),
        root_keys: HashMap::new(),
        audio_channels: audio_channels(fl),
        patterns: BTreeMap::new(),
        slot_map: HashMap::new(),
        registry: Registry::with_builtins(),
        missing: Vec::new(),
    };
    for warning in &fl.warnings {
        converter.warnings.push(warning.clone());
    }
    converter.song(stem);
    converter.channels();
    converter.patterns();
    converter.playlist();
    converter.mixer();
    FlpImport {
        project: converter.project,
        warnings: converter.warnings.lines,
        missing_samples: converter.missing,
    }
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

fn mixer_gain(raw: i32) -> f32 {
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
/// or behind a `%FLStudio...%` placeholder.
fn find_sample(raw: &str, folder: &Path) -> SampleLookup {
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
                self.warnings.push(format!(
                    "Automation clip \"{name}\" was not imported: FL automation is not read yet."
                ));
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
                let (config, matched) = processor(&names, GENERATOR_MAP);
                let shown = names.first().copied().unwrap_or(plugin);
                if matched {
                    self.warnings.push(format!(
                        "{shown} was replaced by FeatherDAW's {}; its sound settings were not \
                         carried over.",
                        builtin_name(&self.registry, &config.processor)
                    ));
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
        let lookup = find_sample(raw, self.folder);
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
            self.warnings.push(format!(
                "Sample for \"{channel}\" not found: {raw}. Put it beside the .flp or in a \
                 library folder."
            ));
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
        if usize::from(insert) < MAX_MIXER_TRACKS {
            MixerTrackIndex(insert)
        } else {
            self.warnings.push(format!(
                "Channel \"{name}\" played through insert {insert}; FeatherDAW has {} inserts, \
                 so it plays through master.",
                MAX_MIXER_TRACKS - 1
            ));
            MixerTrackIndex::MASTER
        }
    }

    fn patterns(&mut self) {
        let fl = self.fl;
        let mut fine_pitch = 0usize;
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
                if note.fine_pitch != NOTE_FINE_PITCH_CENTRE {
                    fine_pitch += 1;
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
            self.project.patterns.push(pattern);
        }
        if fine_pitch > 0 {
            self.warnings.push(format!(
                "{fine_pitch} notes have fine pitch, which FeatherDAW notes do not store; they \
                 play in tune."
            ));
        }
        if orphans > 0 {
            self.warnings.push(format!(
                "{orphans} notes were dropped: their channel was not imported."
            ));
        }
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
                "{skipped} playlist clips were not imported (automation clips or missing \
                 patterns)."
            ));
        }
        if fl.arrangements > 1 {
            self.warnings.push(format!(
                "Only the first of {} arrangements was imported.",
                fl.arrangements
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
        let offset = if item.start_offset.is_finite() && item.start_offset > 0.0 {
            self.ticks(item.start_offset as u32)
        } else {
            Tick::ZERO
        };
        let source = match source {
            Source::Pattern(number) => ClipSource::Pattern {
                pattern: *self.patterns.get(&number)?,
                offset,
            },
            Source::Channel(fl_channel) => {
                let channel = *self.channels.get(&fl_channel)?;
                let audio = self.project.channels.iter().any(|candidate| {
                    candidate.id == channel
                        && matches!(candidate.kind, ChannelKind::AudioClip { .. })
                });
                if !audio {
                    return None;
                }
                if offset > Tick::ZERO {
                    self.warnings.push(
                        "Audio clip start offsets were not imported; those clips start at the \
                         beginning of their sample."
                            .to_owned(),
                    );
                }
                ClipSource::Audio {
                    channel,
                    offset_frames: 0,
                    audio: Default::default(),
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

    fn mixer(&mut self) {
        let fl = self.fl;
        let count = self.project.mixer.tracks.len();
        let mut dropped = false;
        for (index, insert) in fl.inserts.iter().enumerate() {
            if index >= count {
                dropped |= !insert.slots.is_empty() || insert.name.is_some();
                continue;
            }
            self.insert(index, insert);
        }
        if dropped {
            self.warnings.push(format!(
                "FeatherDAW has {} inserts; effects and names on higher FL inserts were not \
                 imported.",
                count - 1
            ));
        }
        for param in &fl.params {
            self.param(param);
        }
    }

    fn insert(&mut self, index: usize, insert: &FlInsert) {
        let count = self.project.mixer.tracks.len();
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
            let (config, matched) = processor(&names, EFFECT_MAP);
            if matched {
                self.warnings.push(format!(
                    "{shown} was replaced by FeatherDAW's {}; its settings were not carried \
                     over.",
                    builtin_name(&self.registry, &config.processor)
                ));
            } else {
                self.warnings.push(format!(
                    "{shown} has no FeatherDAW match; its mixer slot keeps a silent placeholder."
                ));
            }
            let id = self.project.allocate_effect_slot_id();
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
        let track = &mut self.project.mixer.tracks[index];
        if let Some(name) = &insert.name {
            track.name = name.clone();
        }
        if let Some(value) = insert.color {
            track.color = color(value);
        }
        track.effects = effects.into_iter().map(|(_, effect)| effect).collect();
        if index == 0 {
            return;
        }
        let targets: Vec<usize> = insert
            .routes
            .iter()
            .enumerate()
            .filter(|(target, routed)| **routed && *target != index && *target < count)
            .map(|(target, _)| target)
            .collect();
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
        let Some(track) = self.project.mixer.tracks.get_mut(index) else {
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
                let target = u16::from(param.id - PARAM_ROUTE_FIRST);
                let level = (param.value as f32 / MIXER_LEVEL_FULL)
                    .clamp(0.0, studio_core::MIXER_SEND_LEVEL_MAX);
                if let Some(send) = track
                    .sends
                    .iter_mut()
                    .find(|send| send.to == MixerTrackIndex(target))
                {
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
