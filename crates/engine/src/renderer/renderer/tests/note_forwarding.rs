//! A channel's notes forwarded to the note-reading effects of a mixer track.

use studio_core::{EngineCommand, MixerTrackIndex, RenderEffect, RenderSong};

use super::fixture::{RATE, Rig, TICK, note};
use super::processors::{Log, Probe, install, instrument_song, kinds};

/// Slots of the test processors.
const INSTRUMENT: u32 = 0;
const LISTENER: u32 = 1;
const DEAF: u32 = 2;
const ELSEWHERE: u32 = 3;
/// The mixer track the notes go to; the instrument plays into track 1.
const TARGET: u16 = 2;

/// Channel 0's instrument forwards to track 2, which holds a note-reading
/// probe and one that does not read notes. Track 1 also has a note reader,
/// which must hear nothing.
fn routed_song(notes: Vec<studio_core::RenderNote>) -> RenderSong {
    let mut song = instrument_song(notes);
    song.channels[0].voice.note_target = Some(MixerTrackIndex(TARGET));
    let target = usize::from(TARGET);
    song.mixer[target].effects[0] = Some(RenderEffect {
        slot: LISTENER,
        mix: 1.0,
        enabled: true,
    });
    song.mixer[target].effects[1] = Some(RenderEffect {
        slot: DEAF,
        mix: 1.0,
        enabled: true,
    });
    song.mixer[1].effects[0] = Some(RenderEffect {
        slot: ELSEWHERE,
        mix: 1.0,
        enabled: true,
    });
    song
}

struct Logs {
    instrument: Log,
    listener: Log,
    deaf: Log,
    elsewhere: Log,
}

fn rig(song: RenderSong) -> (Rig, Logs) {
    let logs = Logs {
        instrument: Log::default(),
        listener: Log::default(),
        deaf: Log::default(),
        elsewhere: Log::default(),
    };
    let mut rig = Rig::new(song);
    install(
        &mut rig,
        INSTRUMENT,
        Probe::boxed(&logs.instrument, false, 1.0, 0.0),
    );
    install(&mut rig, LISTENER, Probe::listener(&logs.listener));
    install(&mut rig, DEAF, Probe::boxed(&logs.deaf, true, 1.0, 0.0));
    install(&mut rig, ELSEWHERE, Probe::listener(&logs.elsewhere));
    (rig, logs)
}

#[test]
fn scheduled_notes_reach_a_note_reading_effect_on_their_frames() {
    let (mut rig, logs) = rig(routed_song(vec![note(4, 8, 0), note(20, 1, 0)]));
    rig.send(EngineCommand::Play);
    rig.left(RATE as usize / 4);
    let expected = [
        (4 * TICK as u64, "on"),
        (12 * TICK as u64, "off"),
        (20 * TICK as u64, "on"),
        (21 * TICK as u64, "off"),
    ];
    assert_eq!(kinds(&logs.instrument), expected);
    assert_eq!(kinds(&logs.listener), expected);
    assert!(kinds(&logs.deaf).is_empty());
    assert!(kinds(&logs.elsewhere).is_empty());
}

#[test]
fn live_notes_are_forwarded_too() {
    let (mut rig, logs) = rig(routed_song(Vec::new()));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 64,
        velocity: 1.0,
    });
    rig.left(512);
    rig.send(EngineCommand::NoteOff {
        channel: 0,
        key: 64,
    });
    rig.left(512);
    assert_eq!(kinds(&logs.listener), [(0, "on"), (512, "off")]);
}

#[test]
fn without_a_note_target_effects_hear_nothing() {
    let mut song = routed_song(vec![note(4, 8, 0)]);
    song.channels[0].voice.note_target = None;
    let (mut rig, logs) = rig(song);
    rig.send(EngineCommand::Play);
    rig.left(RATE as usize / 4);
    assert_eq!(kinds(&logs.instrument).len(), 2);
    assert!(kinds(&logs.listener).is_empty());
}

#[test]
fn moving_the_note_target_ends_the_notes_held_on_the_old_track() {
    let (mut rig, logs) = rig(routed_song(Vec::new()));
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 64,
        velocity: 1.0,
    });
    rig.left(512);
    let mut moved = routed_song(Vec::new());
    moved.channels[0].voice.note_target = None;
    rig.send(EngineCommand::SwapSong(Box::new(moved)));
    rig.left(512);
    assert_eq!(kinds(&logs.listener), [(0, "on"), (512, "all off")]);
}
