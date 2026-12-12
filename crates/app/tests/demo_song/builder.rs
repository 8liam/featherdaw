//! Builds the demo song with the project crate APIs.

use std::path::PathBuf;

use studio_core::{
    Automation, AutomationPoint, AutomationTarget, Bpm, Channel, ChannelKind, Clip, ClipSource,
    CurveShape, EffectSlot, MixerAutomation, MixerTrackIndex, Note, Pattern, PatternLane,
    PatternLength, ProcessorKey, Project, Rgb, SampleRef, Tick,
};
use studio_plugin::{
    ParamDescriptor, ProcessorConfig, ProcessorId, ProcessorState, Registry, builtin,
};

pub const TEMPO: f64 = 140.0;
pub const BAR: u64 = 384;
pub const STEP: u64 = 24;
const STEPS_PER_BAR: u32 = 16;
/// Fixed so regenerating the file gives the same bytes.
const CREATED_UNIX_SECS: u64 = 1_780_000_000;
pub const SONG_NAME: &str = "Night drive";

/// Section starts in bars. The drop is the two drop sections.
pub const BUILD_START: u64 = 8;
pub const DROP_A_START: u64 = 12;
pub const BREAK_START: u64 = 28;
pub const DROP_B_START: u64 = 32;
pub const OUTRO_START: u64 = 40;
pub const SONG_BARS: u64 = 48;

const MASTER: MixerTrackIndex = MixerTrackIndex(0);
const DRUM_BUS: MixerTrackIndex = MixerTrackIndex(1);
const HAT_BUS: MixerTrackIndex = MixerTrackIndex(2);
const BASS_BUS: MixerTrackIndex = MixerTrackIndex(3);
const CHORD_BUS: MixerTrackIndex = MixerTrackIndex(4);
const LEAD_BUS: MixerTrackIndex = MixerTrackIndex(5);
const PLUCK_BUS: MixerTrackIndex = MixerTrackIndex(6);
const FX_BUS: MixerTrackIndex = MixerTrackIndex(7);

/// Mixer gain of a strip at rest: the range is 0 to 2.
const UNITY: f32 = 1.0;

const KICK: &str = "Drums/Kicks/Kick - Hard.wav";
const SNARE: &str = "Drums/Snares/Snare - Bright.wav";
const CLAP: &str = "Drums/Claps/Clap - Room.wav";
const HAT: &str = "Drums/Hats/Hat - Closed Tight.wav";
const OPEN_HAT: &str = "Drums/Hats/Hat - Open.wav";
const SHAKER: &str = "Drums/Percussion/Shaker - Pocket.wav";
const CRASH: &str = "Drums/Cymbals/Crash - Wash.wav";
const RISER: &str = "FX/Riser - Air.wav";
const IMPACT: &str = "FX/Impact - Sub.wav";
const SUB_808: &str = "Drums/808/808 - Round [C1].wav";
/// MIDI key of the 808's tuned note, C1, with C4 at 60.
const SUB_808_ROOT: u8 = 24;
const DRUM_KEY: u8 = 60;

/// Chord voicings in F minor, two bars each: Fm, Db, Ab, Eb.
const CHORDS: [[u8; 3]; 4] = [[53, 56, 60], [49, 53, 56], [56, 60, 63], [51, 55, 58]];
/// 808 roots for the same bars: F1, Db1, Ab1, Eb1.
const BASS_ROOTS: [u8; 4] = [29, 25, 32, 27];
/// Arpeggio shape in semitones above the chord's lowest note.
const ARP: [u8; 8] = [12, 19, 24, 19, 16, 19, 24, 28];
/// Lead melody over eight bars: (step, key, length in steps, velocity).
const LEAD: [(u32, u8, u32, f32); 14] = [
    (0, 77, 6, 0.9),
    (8, 80, 4, 0.8),
    (12, 77, 4, 0.8),
    (16, 73, 6, 0.9),
    (24, 77, 8, 0.8),
    (32, 80, 6, 0.9),
    (40, 84, 4, 0.85),
    (44, 80, 4, 0.8),
    (48, 75, 6, 0.9),
    (56, 79, 8, 0.8),
    (64, 77, 6, 0.9),
    (72, 80, 6, 0.85),
    (80, 84, 12, 0.95),
    (96, 82, 28, 0.9),
];

fn bars(count: u64) -> Tick {
    Tick(count * BAR)
}

fn descriptor(registry: &Registry, id: &str, name: &str) -> ParamDescriptor {
    let factory = registry
        .get(&ProcessorId::new(id))
        .unwrap_or_else(|| panic!("{id} is not registered"));
    let instance = factory
        .create(&ProcessorState::default())
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .unwrap_or_else(|| panic!("{id} has no parameter {name}"))
        .clone()
}

/// A processor with the named parameters set to plain values.
fn configured(registry: &Registry, id: &str, params: &[(&str, f64)]) -> ProcessorConfig {
    let mut config = ProcessorConfig::new(ProcessorId::new(id));
    for (name, value) in params {
        let param = descriptor(registry, id, name);
        config.state.set_param(param.id, Some(param.clamp(*value)));
    }
    config
}

struct Builder<'a> {
    project: Project,
    registry: &'a Registry,
}

impl Builder<'_> {
    fn sample(&mut self, relative: &str) -> studio_core::SampleId {
        let id = self.project.allocate_sample_id();
        self.project.samples.push(SampleRef {
            id,
            path: PathBuf::from(format!("pack:/{relative}")),
            relative_path: None,
        });
        id
    }

    fn sampler(
        &mut self,
        name: &str,
        sample: &str,
        root_key: u8,
        (bus, volume, pan, color): (MixerTrackIndex, f32, f32, u32),
    ) -> studio_core::ChannelId {
        let sample = self.sample(sample);
        let id = self.project.allocate_channel_id();
        let mut channel = Channel::sampler(id, name);
        channel.kind = ChannelKind::Sampler {
            sample: Some(sample),
            root_key,
        };
        channel.mixer_track = bus;
        channel.volume = volume;
        channel.pan = pan;
        channel.color = Rgb(color);
        self.project.channels.push(channel);
        id
    }

    fn instrument(
        &mut self,
        name: &str,
        processor: ProcessorConfig,
        bus: MixerTrackIndex,
        volume: f32,
        color: u32,
    ) -> studio_core::ChannelId {
        let id = self.project.allocate_channel_id();
        let mut channel = Channel::instrument(id, name, processor);
        channel.mixer_track = bus;
        channel.volume = volume;
        channel.color = Rgb(color);
        self.project.channels.push(channel);
        id
    }

    fn effect(
        &mut self,
        bus: MixerTrackIndex,
        id: &str,
        params: &[(&str, f64)],
    ) -> studio_core::EffectSlotId {
        let slot = self.project.allocate_effect_slot_id();
        let processor = configured(self.registry, id, params);
        self.project.mixer.tracks[usize::from(bus.0)]
            .effects
            .push(EffectSlot::new(slot, processor));
        slot
    }

    fn bus(&mut self, bus: MixerTrackIndex, name: &str, color: u32, volume: f32) {
        let track = &mut self.project.mixer.tracks[usize::from(bus.0)];
        track.name = name.to_owned();
        track.color = Rgb(color);
        track.volume = volume;
    }

    fn pattern(&mut self, name: &str, color: u32, bar_count: u32) -> usize {
        let id = self.project.allocate_pattern_id();
        let mut pattern = Pattern::numbered(id, self.project.patterns.len() + 1);
        pattern.name = name.to_owned();
        pattern.color = Rgb(color);
        pattern.length = PatternLength::Steps(bar_count * STEPS_PER_BAR);
        self.project.patterns.push(pattern);
        self.project.patterns.len() - 1
    }

    fn notes(
        &mut self,
        pattern: usize,
        channel: studio_core::ChannelId,
        notes: &[(u32, u8, u32, f32)],
    ) {
        let notes = notes
            .iter()
            .map(|&(step, key, length, velocity)| Note {
                id: self.project.allocate_note_id(),
                start: Tick(u64::from(step) * STEP),
                length: Tick(u64::from(length) * STEP),
                key,
                velocity,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            })
            .collect();
        self.project.patterns[pattern]
            .lanes
            .push(PatternLane { channel, notes });
    }

    fn track(&mut self, index: usize, name: &str, color: u32) -> studio_core::PlaylistTrackId {
        let track = &mut self.project.playlist.tracks[index];
        track.name = name.to_owned();
        track.color = Rgb(color);
        track.id
    }

    fn place(
        &mut self,
        track: studio_core::PlaylistTrackId,
        pattern: usize,
        from_bar: u64,
        to_bar: u64,
    ) {
        let id = self.project.allocate_clip_id();
        self.project.playlist.clips.push(Clip {
            id,
            track,
            start: bars(from_bar),
            length: bars(to_bar - from_bar),
            source: ClipSource::Pattern {
                pattern: self.project.patterns[pattern].id,
                offset: Tick::ZERO,
            },
            muted: false,
        });
    }

    /// An envelope clip. `points` are (bar offset, plain value).
    fn automate(
        &mut self,
        track: studio_core::PlaylistTrackId,
        name: &str,
        target: AutomationTarget,
        scale: impl Fn(f64) -> f64,
        points: &[(f64, f64)],
        from_bar: u64,
    ) {
        let id = self.project.allocate_automation_id();
        let length = points.last().map_or(0.0, |point| point.0);
        let mut automation = Automation::flat(id, name, target, 0.0, Tick(0));
        automation.points = points
            .iter()
            .map(|&(bar, plain)| AutomationPoint {
                time: Tick((bar * BAR as f64) as u64),
                value: scale(plain) as f32,
                shape: CurveShape::Single,
                tension: 0.0,
            })
            .collect();
        self.project.automation.push(automation);
        let clip = self.project.allocate_clip_id();
        self.project.playlist.clips.push(Clip {
            id: clip,
            track,
            start: bars(from_bar),
            length: Tick((length * BAR as f64) as u64),
            source: ClipSource::Automation {
                automation: id,
                offset: Tick::ZERO,
            },
            muted: false,
        });
    }
}

/// The finished demo project.
pub fn build(registry: &Registry) -> Project {
    let mut project = Project::new_default();
    project.meta.name = SONG_NAME.to_owned();
    project.meta.created_unix_secs = CREATED_UNIX_SECS;
    project.tempo = Bpm(TEMPO);
    project.channels.clear();
    project.patterns.clear();
    let mut b = Builder { project, registry };

    // Mixer.
    b.bus(DRUM_BUS, "Drums", 0xc9604a, UNITY);
    b.bus(HAT_BUS, "Hats", 0xd1a24a, UNITY);
    b.bus(BASS_BUS, "808", 0x7a5ad0, UNITY);
    b.bus(CHORD_BUS, "Chords", 0x4a9bc9, UNITY);
    b.bus(LEAD_BUS, "Lead", 0x5ac9a3, UNITY);
    b.bus(PLUCK_BUS, "Pluck", 0x8fc95a, UNITY);
    b.bus(FX_BUS, "FX", 0x9a9a9a, UNITY);
    b.effect(
        DRUM_BUS,
        builtin::COMPRESSOR_ID,
        &[
            ("Threshold", -14.0),
            ("Ratio", 3.0),
            ("Attack", 12.0),
            ("Release", 110.0),
            ("Makeup", 1.5),
        ],
    );
    b.effect(
        HAT_BUS,
        builtin::FILTER_ID,
        &[("Mode", 1.0), ("Cutoff", 450.0), ("Resonance", 0.1)],
    );
    b.effect(
        BASS_BUS,
        builtin::COMPRESSOR_ID,
        &[
            ("Threshold", -16.0),
            ("Ratio", 4.0),
            ("Attack", 20.0),
            ("Release", 160.0),
        ],
    );
    let chord_filter = b.effect(
        CHORD_BUS,
        builtin::FILTER_ID,
        &[("Mode", 0.0), ("Cutoff", 400.0), ("Resonance", 0.25)],
    );
    b.effect(CHORD_BUS, builtin::CHORUS_ID, &[]);
    b.effect(
        CHORD_BUS,
        builtin::REVERB_ID,
        &[("Size", 0.75), ("Decay", 3200.0), ("Mix", 0.3)],
    );
    b.effect(
        LEAD_BUS,
        builtin::DELAY_ID,
        &[
            ("Sync", 4.0),
            ("Feedback", 0.42),
            ("Mix", 0.3),
            ("Ping-pong", 1.0),
        ],
    );
    b.effect(
        LEAD_BUS,
        builtin::REVERB_ID,
        &[("Size", 0.6), ("Decay", 2200.0), ("Mix", 0.22)],
    );
    b.effect(
        PLUCK_BUS,
        builtin::DELAY_ID,
        &[("Sync", 3.0), ("Feedback", 0.35), ("Mix", 0.28)],
    );
    b.effect(
        PLUCK_BUS,
        builtin::REVERB_ID,
        &[("Size", 0.5), ("Decay", 1800.0), ("Mix", 0.2)],
    );
    b.effect(
        FX_BUS,
        builtin::REVERB_ID,
        &[("Size", 0.9), ("Decay", 4500.0), ("Mix", 0.35)],
    );
    b.effect(
        MASTER,
        builtin::COMPRESSOR_ID,
        &[
            ("Threshold", -9.0),
            ("Ratio", 2.2),
            ("Attack", 30.0),
            ("Release", 160.0),
            ("Knee", 8.0),
            ("Makeup", 1.0),
        ],
    );
    b.effect(
        MASTER,
        builtin::LIMITER_ID,
        &[("Gain", 1.5), ("Ceiling", -1.0), ("Release", 80.0)],
    );

    // Channels.
    let kick = b.sampler("Kick", KICK, DRUM_KEY, (DRUM_BUS, 0.95, 0.0, 0xc9604a));
    let snare = b.sampler("Snare", SNARE, DRUM_KEY, (DRUM_BUS, 0.8, 0.0, 0xc98a4a));
    let clap = b.sampler("Clap", CLAP, DRUM_KEY, (DRUM_BUS, 0.7, 0.0, 0xc9b04a));
    let hat = b.sampler("Hat", HAT, DRUM_KEY, (HAT_BUS, 0.55, -0.15, 0xd1a24a));
    let open_hat = b.sampler(
        "Open hat",
        OPEN_HAT,
        DRUM_KEY,
        (HAT_BUS, 0.5, 0.2, 0xd1c04a),
    );
    let shaker = b.sampler("Shaker", SHAKER, DRUM_KEY, (HAT_BUS, 0.45, 0.25, 0xb0c94a));
    let sub = b.sampler(
        "808",
        SUB_808,
        SUB_808_ROOT,
        (BASS_BUS, 0.95, 0.0, 0x7a5ad0),
    );
    let chords = b.instrument(
        "Chords",
        configured(
            registry,
            builtin::TRIOSC_ID,
            &[
                ("Osc 1 Wave", 2.0),
                ("Osc 2 Wave", 2.0),
                ("Osc 2 Coarse", 0.0),
                ("Osc 2 Fine (cents)", 9.0),
                ("Osc 2 Level", 0.5),
                ("Osc 3 Level", 0.0),
                ("Unison Voices", 3.0),
                ("Amp Attack", 40.0),
                ("Amp Release", 700.0),
                ("Amp Sustain", 0.8),
                ("Cutoff", 5000.0),
                ("Level", 0.5),
            ],
        ),
        CHORD_BUS,
        0.8,
        0x4a9bc9,
    );
    let lead = b.instrument(
        "Lead",
        configured(
            registry,
            builtin::FM_ID,
            &[
                ("Carrier Ratio", 1.0),
                ("Modulator Ratio", 2.0),
                ("FM Depth", 1.8),
                ("Amp Sustain", 0.6),
                ("Level", 0.5),
            ],
        ),
        LEAD_BUS,
        0.75,
        0x5ac9a3,
    );
    let pluck = b.instrument(
        "Pluck",
        configured(
            registry,
            builtin::TRIOSC_ID,
            &[
                ("Osc 1 Wave", 1.0),
                ("Osc 2 Wave", 2.0),
                ("Osc 2 Coarse", 12.0),
                ("Osc 2 Level", 0.3),
                ("Osc 3 Level", 0.0),
                ("Amp Attack", 1.0),
                ("Amp Decay", 180.0),
                ("Amp Sustain", 0.0),
                ("Amp Release", 120.0),
                ("Cutoff", 3500.0),
                ("Level", 0.5),
            ],
        ),
        PLUCK_BUS,
        0.7,
        0x8fc95a,
    );
    let crash = b.sampler("Crash", CRASH, DRUM_KEY, (FX_BUS, 0.6, 0.0, 0x9a9a9a));
    let riser = b.sampler("Riser", RISER, DRUM_KEY, (FX_BUS, 0.7, 0.0, 0x9a9a9a));
    let impact = b.sampler("Impact", IMPACT, DRUM_KEY, (FX_BUS, 0.8, 0.0, 0x9a9a9a));

    // Patterns.
    let drums = b.pattern("Drums", 0xc9604a, 2);
    let kicks = [0, 6, 10, 16, 22, 26, 30].map(|step| (step, DRUM_KEY, 1, 0.95));
    b.notes(drums, kick, &kicks);
    b.notes(
        drums,
        snare,
        &[(8, DRUM_KEY, 1, 0.9), (24, DRUM_KEY, 1, 0.9)],
    );
    b.notes(
        drums,
        clap,
        &[(8, DRUM_KEY, 1, 0.8), (24, DRUM_KEY, 1, 0.8)],
    );

    let hats = b.pattern("Hats", 0xd1a24a, 2);
    let closed: Vec<_> = (0..32)
        .filter(|step| step % 2 == 0 && *step != 14 && *step != 30)
        .map(|step| (step, DRUM_KEY, 1, if step % 4 == 0 { 0.8 } else { 0.55 }))
        .chain([12, 13, 28, 29, 31].map(|step| (step, DRUM_KEY, 1, 0.45)))
        .collect();
    let open = [(14, DRUM_KEY, 1, 0.7), (30, DRUM_KEY, 1, 0.7)];
    let shake: Vec<_> = (0..32)
        .map(|step| (step, DRUM_KEY, 1, if step % 4 == 2 { 0.7 } else { 0.35 }))
        .collect();
    b.notes(hats, hat, &closed);
    b.notes(hats, open_hat, &open);
    b.notes(hats, shaker, &shake);
    b.notes(drums, hat, &closed);
    b.notes(drums, open_hat, &open);

    let bass = b.pattern("808", 0x7a5ad0, 8);
    let mut bass_notes = Vec::new();
    for (index, root) in BASS_ROOTS.iter().enumerate() {
        let base = index as u32 * 32;
        bass_notes.extend([
            (base, *root, 8, 0.95),
            (base + 10, *root, 4, 0.85),
            (base + 16, *root, 8, 0.95),
            (base + 26, *root + 12, 3, 0.8),
            (base + 30, *root, 2, 0.8),
        ]);
    }
    b.notes(bass, sub, &bass_notes);

    let pads = b.pattern("Chords", 0x4a9bc9, 8);
    let mut chord_notes = Vec::new();
    for (index, chord) in CHORDS.iter().enumerate() {
        for key in chord {
            chord_notes.push((index as u32 * 32, *key, 30, 0.8));
        }
    }
    b.notes(pads, chords, &chord_notes);

    let arp = b.pattern("Pluck", 0x8fc95a, 8);
    let mut arp_notes = Vec::new();
    for (index, chord) in CHORDS.iter().enumerate() {
        for bar in 0..2u32 {
            for (position, offset) in ARP.iter().enumerate() {
                let step = index as u32 * 32 + bar * 16 + position as u32 * 2;
                let velocity = if position % 2 == 0 { 0.8 } else { 0.55 };
                arp_notes.push((step, chord[0] + offset, 2, velocity));
            }
        }
    }
    b.notes(arp, pluck, &arp_notes);

    let melody = b.pattern("Lead", 0x5ac9a3, 8);
    b.notes(melody, lead, &LEAD);

    let roll = b.pattern("Snare roll", 0xc98a4a, 4);
    let mut roll_notes = Vec::new();
    for bar in 0..4u32 {
        let spacing = [4, 2, 2, 1][bar as usize];
        let mut step = 0;
        while step < 16 {
            roll_notes.push((bar * 16 + step, DRUM_KEY, 1, 0.45 + 0.13 * bar as f32));
            step += spacing;
        }
    }
    b.notes(roll, snare, &roll_notes);
    let build_kicks = [0, 16, 32, 40, 48, 52, 56, 60].map(|step| (step, DRUM_KEY, 1, 0.8));
    b.notes(roll, kick, &build_kicks);

    let riser_hit = b.pattern("Riser", 0x9a9a9a, 4);
    b.notes(riser_hit, riser, &[(10, DRUM_KEY, 1, 0.9)]);
    let drop_hit = b.pattern("Impact", 0x9a9a9a, 1);
    b.notes(drop_hit, impact, &[(0, DRUM_KEY, 1, 0.9)]);
    b.notes(drop_hit, crash, &[(0, DRUM_KEY, 1, 0.7)]);

    // Playlist.
    let t_drums = b.track(0, "Drums", 0xc9604a);
    let t_hats = b.track(1, "Hats", 0xd1a24a);
    let t_bass = b.track(2, "808", 0x7a5ad0);
    let t_chords = b.track(3, "Chords", 0x4a9bc9);
    let t_pluck = b.track(4, "Pluck", 0x8fc95a);
    let t_lead = b.track(5, "Lead", 0x5ac9a3);
    let t_fx = b.track(6, "FX", 0x9a9a9a);
    let t_filter = b.track(7, "Filter", 0x9c6ad0);
    let t_fade = b.track(8, "Master fade", 0x9c6ad0);

    b.project.playlist.tracks.truncate(9);
    b.place(t_chords, pads, 0, BREAK_START);
    b.place(t_chords, pads, BREAK_START, OUTRO_START);
    b.place(t_chords, pads, OUTRO_START, SONG_BARS);
    b.place(t_pluck, arp, 4, DROP_A_START);
    b.place(t_pluck, arp, DROP_B_START, SONG_BARS);
    b.place(t_pluck, arp, BREAK_START, DROP_B_START);
    b.place(t_hats, hats, 4, DROP_A_START);
    b.place(t_hats, hats, OUTRO_START, OUTRO_START + 4);
    b.place(t_drums, roll, BUILD_START, DROP_A_START);
    b.place(t_drums, drums, DROP_A_START, BREAK_START);
    b.place(t_drums, drums, DROP_B_START, OUTRO_START);
    b.place(t_bass, bass, DROP_A_START, BREAK_START - 4);
    b.place(t_bass, bass, BREAK_START - 4, BREAK_START);
    b.place(t_bass, bass, DROP_B_START, OUTRO_START);
    b.place(t_lead, melody, DROP_A_START + 4, BREAK_START);
    b.place(t_lead, melody, DROP_B_START, OUTRO_START);
    b.place(t_fx, riser_hit, BUILD_START, DROP_A_START);
    b.place(t_fx, drop_hit, DROP_A_START, DROP_A_START + 1);
    b.place(t_fx, drop_hit, DROP_B_START, DROP_B_START + 1);

    // Automation.
    let cutoff = descriptor(registry, builtin::FILTER_ID, "Cutoff");
    let slot = ProcessorKey::Effect(chord_filter);
    let sweep = |plain: f64| cutoff.to_normalized(plain);
    let target = AutomationTarget::Processor {
        owner: slot,
        param: cutoff.id,
    };
    b.automate(
        t_filter,
        "Chord filter sweep",
        target,
        sweep,
        &[(0.0, 400.0), (8.0, 2200.0), (12.0, 16_000.0)],
        0,
    );
    b.automate(
        t_filter,
        "Break filter",
        target,
        sweep,
        &[(0.0, 16_000.0), (3.0, 500.0), (4.0, 16_000.0)],
        BREAK_START,
    );
    b.automate(
        t_fade,
        "Outro fade",
        AutomationTarget::MixerTrack {
            track: MASTER,
            param: MixerAutomation::Volume,
        },
        |plain| plain / 2.0,
        &[(0.0, 1.0), (4.0, 1.0), (8.0, 0.0)],
        OUTRO_START,
    );

    sort(&mut b.project);
    b.project
}

fn sort(project: &mut Project) {
    for pattern in &mut project.patterns {
        pattern.lanes.sort_by_key(|lane| lane.channel);
        for lane in &mut pattern.lanes {
            lane.notes.sort_by_key(|note| (note.start, note.id));
        }
    }
    project
        .playlist
        .clips
        .sort_by_key(|clip| (clip.start, clip.id));
    project.samples.sort_by_key(|sample| sample.id);
}
