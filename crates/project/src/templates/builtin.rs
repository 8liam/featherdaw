//! Templates built in code from built-in processors, so they always match
//! the current project format.

use studio_core::{
    Bpm, Channel, Clip, ClipSource, EffectSlot, MixerTrackIndex, Note, NoteExpression, PPQ,
    PatternLane, Project, STEPS_PER_BEAT, Tick,
};
use studio_plugin::{ProcessorConfig, ProcessorId};

use super::config::*;
use super::types::BuiltinTemplate;

impl BuiltinTemplate {
    /// Every built-in template, in menu order.
    pub const ALL: [Self; 5] = [
        Self::Empty,
        Self::Basic,
        Self::Trap,
        Self::House,
        Self::HipHop,
    ];

    /// The name menus and MCP show.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => EMPTY_NAME,
            Self::Basic => BASIC_NAME,
            Self::Trap => TRAP_NAME,
            Self::House => HOUSE_NAME,
            Self::HipHop => HIP_HOP_NAME,
        }
    }

    /// The template with this name, ignoring case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|template| template.name().eq_ignore_ascii_case(name.trim()))
    }

    /// A new project from this template.
    pub fn project(self) -> Project {
        let mut project = Project::new_default();
        match self {
            // Playlist tracks stay: they are the rows clips go on.
            Self::Empty => {
                project.channels.clear();
                project.patterns.clear();
            }
            Self::Basic => add_effects(&mut project, MixerTrackIndex::MASTER, BASIC_MASTER_EFFECTS),
            Self::Trap => groove(&mut project, &TRAP),
            Self::House => groove(&mut project, &HOUSE),
            Self::HipHop => groove(&mut project, &HIP_HOP),
        }
        project
    }
}

fn processor(id: &str) -> ProcessorConfig {
    ProcessorConfig::new(ProcessorId::new(id))
}

fn add_effects(project: &mut Project, track: MixerTrackIndex, effects: &[&str]) {
    for id in effects {
        let slot = EffectSlot::new(project.allocate_effect_slot_id(), processor(id));
        if let Some(track) = project.mixer.tracks.get_mut(usize::from(track.0)) {
            track.effects.push(slot);
        }
    }
}

/// Swaps the default channels for a drum synth and a bass synth on their
/// own inserts, writes the beat into pattern 1, and loops it in the playlist.
fn groove(project: &mut Project, groove: &Groove) {
    project.tempo = Bpm(groove.tempo);
    project.swing = groove.swing;
    project.channels.clear();
    let step = u64::from(PPQ / STEPS_PER_BEAT);
    let mut lanes = Vec::new();
    for (name, processor_id, insert, effects, notes) in [
        (
            DRUMS_CHANNEL,
            DRUMS_PROCESSOR,
            DRUMS_INSERT,
            groove.drums_effects,
            drum_notes(groove),
        ),
        (
            BASS_CHANNEL,
            BASS_PROCESSOR,
            BASS_INSERT,
            BASS_EFFECTS,
            groove.bass.to_vec(),
        ),
    ] {
        let id = project.allocate_channel_id();
        let mut channel = Channel::instrument(id, name, processor(processor_id));
        channel.mixer_track = MixerTrackIndex(insert);
        project.channels.push(channel);
        if let Some(track) = project.mixer.tracks.get_mut(usize::from(insert)) {
            track.name = name.to_owned();
        }
        add_effects(project, MixerTrackIndex(insert), effects);
        let mut notes: Vec<Note> = notes
            .into_iter()
            .map(|(start, length, key)| Note {
                id: project.allocate_note_id(),
                start: Tick(u64::from(start) * step),
                length: Tick(u64::from(length) * step),
                key,
                velocity: VELOCITY,
                pan: 0.0,
                muted: false,
                expr: NoteExpression::default(),
            })
            .collect();
        notes.sort_by_key(|note| (note.start, note.id));
        lanes.push(PatternLane { channel: id, notes });
    }
    add_effects(project, MixerTrackIndex::MASTER, MASTER_EFFECTS);
    let Some(pattern) = project.patterns.first_mut() else {
        return;
    };
    pattern.lanes = lanes;
    let pattern_id = pattern.id;
    let Some(track) = project.playlist.tracks.first().map(|track| track.id) else {
        return;
    };
    let bar = step * u64::from(BEAT_STEPS);
    let clip = Clip {
        id: project.allocate_clip_id(),
        track,
        start: Tick::ZERO,
        length: Tick(bar * BEAT_BARS),
        source: ClipSource::Pattern {
            pattern: pattern_id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    project.playlist.clips.push(clip);
}

/// One-step drum hits as (step, length, key).
fn drum_notes(groove: &Groove) -> Vec<(u32, u32, u8)> {
    groove
        .drums
        .iter()
        .flat_map(|(key, steps)| steps.iter().map(move |step| (*step, 1, *key)))
        .collect()
}
