#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test fixture"
)]

//! A known song built with plain control commands: 124 BPM, A minor,
//! four-on-the-floor, i-VI-III-VII, an 8-bar intro (chords only) and a
//! 16-bar drop (chords, drums and bass).

use std::path::Path;
use std::sync::Arc;

use studio_control::{
    BitDepthSpec, Command, NoteSpec, PatternClipSpec, RenderOptions, RenderSettings, Response,
    WriteMode, apply, render_wav,
};
use studio_core::{ChannelId, MixerTrackIndex, PatternId, PlaylistTrackId, Project, Tick};
use studio_plugin::Registry;

pub const BPM: f64 = 124.0;
pub const INTRO_BARS: u64 = 8;
pub const DROP_BARS: u64 = 16;
pub const BAR: u64 = 384;
pub const BEAT: u64 = 96;
pub const STEP: u64 = 24;
pub const LOOP_BARS: u64 = 4;
pub const RENDER_RATE: u32 = 44_100;

/// i-VI-III-VII in A minor: pad voicings and bass roots.
pub const LOOP: [([u8; 3], u8); 4] = [
    ([57, 60, 64], 45),
    ([57, 60, 65], 41),
    ([60, 64, 67], 48),
    ([55, 59, 62], 43),
];

fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command).unwrap().response
}

fn instrument(project: &mut Project, name: &str, processor: &str, preset: &str) -> ChannelId {
    let channel = match run(
        project,
        Command::AddInstrumentChannel {
            name: Some(name.into()),
            processor: processor.into(),
            mixer_track: None,
            preset: Some(preset.into()),
        },
    ) {
        Response::ChannelAdded { channel, .. } => channel,
        other => panic!("{other:?}"),
    };
    match run(project, Command::AssignFreeMixerTrack { channel }) {
        Response::MixerTrackAssigned { .. } => {}
        other => panic!("{other:?}"),
    }
    channel
}

fn pattern(project: &mut Project, name: &str, bars: u64) -> PatternId {
    match run(
        project,
        Command::CreatePattern {
            name: Some(name.into()),
            color: None,
            length_steps: Some((bars * 16) as u32),
            index: None,
        },
    ) {
        Response::PatternCreated { pattern } => pattern,
        other => panic!("{other:?}"),
    }
}

fn track(project: &mut Project, name: &str) -> PlaylistTrackId {
    match run(
        project,
        Command::AddPlaylistTrack {
            name: Some(name.into()),
            index: None,
        },
    ) {
        Response::TrackAdded { track } => track,
        other => panic!("{other:?}"),
    }
}

fn note(start: u64, length: u64, key: u8, velocity: f32) -> NoteSpec {
    NoteSpec {
        start: Tick(start),
        length: Tick(length),
        key,
        velocity: Some(velocity),
        ..NoteSpec::default()
    }
}

fn write(project: &mut Project, pattern: PatternId, channel: ChannelId, notes: Vec<NoteSpec>) {
    run(
        project,
        Command::WriteNotes {
            pattern,
            channel,
            notes,
            mode: WriteMode::ReplaceLane,
        },
    );
}

fn processor_of(preset: &str) -> &'static str {
    studio_plugin::find_factory_preset(preset)
        .unwrap()
        .processor
}

/// The reference project.
pub fn reference_project() -> Project {
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: BPM });
    const KICK: &str = "Instruments/Bass Drum/Punchy Kick";
    const SNARE: &str = "Instruments/Drum Synth/Standard Kit";
    const HAT: &str = "Instruments/Drum Synth/Tight Kit";
    const BASS: &str = "Instruments/Synth/Clean Sine Sub";
    const PAD: &str = "Instruments/FM Synth/Soft Organ";
    let kick = instrument(&mut project, "Kick", processor_of(KICK), KICK);
    let snare = instrument(&mut project, "Snare", processor_of(SNARE), SNARE);
    let hat = instrument(&mut project, "Hat", processor_of(HAT), HAT);
    let bass = instrument(&mut project, "Bass", processor_of(BASS), BASS);
    let pad = instrument(&mut project, "Pad", processor_of(PAD), PAD);

    let chords = pattern(&mut project, "Chords", LOOP_BARS);
    let drums = pattern(&mut project, "Drums", LOOP_BARS);
    let bassline = pattern(&mut project, "Bass", LOOP_BARS);
    let mut pad_notes = Vec::new();
    let mut bass_notes = Vec::new();
    for (bar, (voicing, root)) in LOOP.iter().enumerate() {
        let start = bar as u64 * BAR;
        for key in voicing {
            pad_notes.push(note(start, BAR - 4, *key, 0.7));
        }
        for beat in 0..4 {
            bass_notes.push(note(start + beat * BEAT, BEAT * 9 / 10, *root, 0.9));
        }
    }
    write(&mut project, chords, pad, pad_notes);
    write(&mut project, bassline, bass, bass_notes);
    let (mut kicks, mut snares, mut hats) = (Vec::new(), Vec::new(), Vec::new());
    for bar in 0..LOOP_BARS {
        for beat in 0..4 {
            let at = bar * BAR + beat * BEAT;
            kicks.push(note(at, STEP, 36, 1.0));
            if beat % 2 == 1 {
                snares.push(note(at, STEP, 38, 0.9));
            }
            hats.push(note(at + 2 * STEP, STEP, 42, 0.7));
        }
    }
    write(&mut project, drums, kick, kicks);
    write(&mut project, drums, snare, snares);
    write(&mut project, drums, hat, hats);

    let chord_track = track(&mut project, "Chords");
    let drum_track = track(&mut project, "Drums");
    let bass_track = track(&mut project, "Bass");
    let total = INTRO_BARS + DROP_BARS;
    let mut clips = Vec::new();
    for bar in (0..total).step_by(LOOP_BARS as usize) {
        clips.push(PatternClipSpec {
            track: chord_track,
            pattern: chords,
            start: Tick(bar * BAR),
            length: None,
        });
        if bar >= INTRO_BARS {
            for (track, pattern) in [(drum_track, drums), (bass_track, bassline)] {
                clips.push(PatternClipSpec {
                    track,
                    pattern,
                    start: Tick(bar * BAR),
                    length: None,
                });
            }
        }
    }
    run(&mut project, Command::PlacePatternClips { clips });
    let _ = MixerTrackIndex::MASTER;
    project
}

/// Renders `project` to `path` with the built-in processors.
pub fn render(project: &Project, path: &Path) {
    let settings = RenderSettings {
        path: path.to_path_buf(),
        options: RenderOptions {
            bit_depth: BitDepthSpec::Pcm24,
            ..RenderOptions::new(RENDER_RATE)
        },
    };
    render_wav(project, Arc::new(Registry::with_builtins()), &settings).unwrap();
}
