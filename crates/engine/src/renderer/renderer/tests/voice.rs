//! Cut groups, mono, portamento, arpeggios and layer channels.

use std::sync::Arc;

use studio_core::{ArpDirection, ArpSettings, EngineCommand, RenderNote, RenderSong, SampleBuffer};
use studio_plugin::EventKind;

use super::fixture::{LEVEL, RATE, Rig, TICK, channel, note, song};
use super::processors::{Log, Probe, install, instrument_song};

/// Frames after a release when the declick fade has surely ended.
const AFTER_FADE: usize = 200;

/// Left output of one centered voice of the fixture sample.
fn one() -> f32 {
    LEVEL * studio_utils::gain::pan_law(0.0).0
}

fn assert_level(actual: f32, voices: f32) {
    assert!(
        (actual - voices * one()).abs() < 1e-5,
        "{actual} is not {voices} voices"
    );
}

fn silent(frames: usize) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: vec![0.0; frames].into_boxed_slice(),
    })
}

/// A rising line, so the output tells how fast the sample is read.
fn ramp(frames: usize) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: (0..frames).map(|frame| frame as f32 * 1e-5).collect(),
    })
}

fn keyed(mut note: RenderNote, key: u8) -> RenderNote {
    note.key = key;
    note
}

/// The fixture song with a second, silent channel on insert 2.
fn two_channels(notes: Vec<RenderNote>) -> RenderSong {
    let mut song = song(notes);
    let mut quiet = channel(2);
    quiet.sample = Some(silent(RATE as usize * 4));
    song.channels.push(quiet);
    song
}

#[test]
fn a_cut_group_chokes_the_channels_it_cuts() {
    let notes = vec![note(0, 300, 0), note(96, 24, 1)];
    let choke_at = 96 * TICK;

    let mut open = Rig::playing(two_channels(notes.clone()));
    let ringing = open.left(choke_at + 4 * AFTER_FADE);
    assert_level(ringing[choke_at + 2 * AFTER_FADE], 1.0);

    let mut song = two_channels(notes);
    song.channels[0].voice.cut_by = 3;
    song.channels[1].voice.cut = 3;
    let mut rig = Rig::playing(song);
    let out = rig.left(choke_at + 4 * AFTER_FADE);
    assert_level(out[choke_at - 1], 1.0);
    assert!(
        out[choke_at + AFTER_FADE..].iter().all(|s| *s == 0.0),
        "the open hat still rings"
    );
}

#[test]
fn cut_itself_silences_the_channels_earlier_note() {
    let notes = vec![note(0, 300, 0), note(96, 300, 0)];
    let at = 96 * TICK + AFTER_FADE;
    let mut song = song(notes);
    song.channels[0].voice.cut = 4;
    song.channels[0].voice.cut_by = 4;
    let mut rig = Rig::playing(song);
    let out = rig.left(at + 1);
    assert_level(out[96 * TICK - 1], 1.0);
    assert_level(out[at], 1.0);
}

#[test]
fn a_cut_group_leaves_other_groups_alone() {
    let mut song = two_channels(vec![note(0, 300, 0), note(96, 24, 1)]);
    song.channels[0].voice.cut_by = 2;
    song.channels[1].voice.cut = 3;
    let mut rig = Rig::playing(song);
    let out = rig.left(96 * TICK + 2 * AFTER_FADE);
    assert_level(out[96 * TICK + AFTER_FADE], 1.0);
}

#[test]
fn mono_steals_the_sounding_voice() {
    let notes = vec![note(0, 300, 0), note(96, 300, 0)];
    let at = 96 * TICK + AFTER_FADE;

    let mut poly = Rig::playing(song(notes.clone()));
    assert_level(poly.left(at + 1)[at], 2.0);

    let mut mono_song = song(notes);
    mono_song.channels[0].voice.mono = true;
    let mut mono = Rig::playing(mono_song);
    assert_level(mono.left(at + 1)[at], 1.0);
}

/// A sampler cannot bend a sounding voice, so a Slide note starts a new
/// gliding voice and mono still releases the old one.
#[test]
fn a_slide_on_a_mono_sampler_still_steals_the_voice() {
    let slide = RenderNote {
        glide: studio_core::Glide::Slide,
        ..keyed(note(96, 300, 0), 72)
    };
    let mut song = song(vec![keyed(note(0, 300, 0), 60), slide]);
    song.channels[0].voice.mono = true;
    let at = 96 * TICK + AFTER_FADE;
    let mut rig = Rig::playing(song);
    assert_level(rig.left(at + 1)[at], 1.0);
}

#[test]
fn portamento_glides_from_the_previous_key() {
    let mut song = song(vec![keyed(note(0, 96, 0), 60), keyed(note(96, 300, 0), 72)]);
    song.channels[0].sample = Some(ramp(RATE as usize * 4));
    song.channels[0].voice.mono = true;
    song.channels[0].voice.porta = true;
    song.channels[0].voice.slide_ms = 50.0;
    let start = 96 * TICK;
    let glide = RATE as usize / 20;
    let mut rig = Rig::playing(song);
    let out = rig.left(start + 2 * glide);
    let speed = |at: usize| (out[at + 1] - out[at]) / 1e-5 / studio_utils::gain::pan_law(0.0).0;
    // The octave up starts near the old key's speed, once the stolen voice
    // has faded, and arrives at double.
    let early = speed(start + AFTER_FADE);
    assert!(early > 1.0 && early < 1.15, "{early}");
    let middle = speed(start + glide / 2);
    assert!(middle > 1.2 && middle < 1.8, "{middle}");
    assert!((speed(start + glide + 10) - 2.0).abs() < 1e-3);
}

#[test]
fn without_portamento_a_note_starts_on_pitch() {
    let mut song = song(vec![keyed(note(0, 96, 0), 60), keyed(note(96, 300, 0), 72)]);
    song.channels[0].sample = Some(ramp(RATE as usize * 4));
    song.channels[0].voice.mono = true;
    let start = 96 * TICK;
    let mut rig = Rig::playing(song);
    let out = rig.left(start + 2 * AFTER_FADE);
    let gain = studio_utils::gain::pan_law(0.0).0;
    let at = start + AFTER_FADE;
    assert!(((out[at + 1] - out[at]) / 1e-5 / gain - 2.0).abs() < 1e-2);
}

#[test]
fn fine_pitch_detunes_a_sampler_note() {
    // 120 cents up reads the sample 2^(120 / 1200) times as fast.
    let detuned = RenderNote {
        fine_pitch: 120.0,
        ..note(0, 300, 0)
    };
    let mut song = song(vec![detuned]);
    song.channels[0].sample = Some(ramp(RATE as usize * 4));
    let mut rig = Rig::playing(song);
    let out = rig.left(4 * AFTER_FADE);
    let gain = studio_utils::gain::pan_law(0.0).0;
    let at = 2 * AFTER_FADE;
    let speed = (out[at + 1] - out[at]) / 1e-5 / gain;
    assert!((speed - 2f32.powf(0.1)).abs() < 1e-3, "{speed}");
}

fn note_events(log: &Log) -> Vec<(u64, &'static str, u8)> {
    log.lock()
        .unwrap()
        .iter()
        .filter_map(|(frame, kind)| match kind {
            EventKind::NoteOn(note) => Some((*frame, "on", note.key)),
            EventKind::NoteOff(note) => Some((*frame, "off", note.key)),
            _ => None,
        })
        .collect()
}

#[test]
fn mono_ends_an_instrument_note_before_the_next() {
    let log = Log::default();
    let mut song = instrument_song(vec![keyed(note(0, 300, 0), 60), keyed(note(96, 24, 0), 64)]);
    song.channels[0].voice.mono = true;
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(130 * TICK);
    let at = 96 * TICK as u64;
    assert_eq!(
        note_events(&log),
        [
            (0, "on", 60),
            (at, "off", 60),
            (at, "on", 64),
            (at + 24 * TICK as u64, "off", 64),
        ]
    );
}

#[test]
fn a_cut_group_ends_instrument_notes() {
    let log = Log::default();
    let mut song = instrument_song(vec![note(0, 300, 0), note(48, 12, 1)]);
    let mut quiet = channel(2);
    quiet.sample = Some(silent(RATE as usize));
    quiet.voice.cut = 1;
    song.channels.push(quiet);
    song.channels[0].voice.cut_by = 1;
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(330 * TICK);
    assert_eq!(
        note_events(&log),
        [(0, "on", 60), (48 * TICK as u64, "off", 60)]
    );
}

#[test]
fn an_arpeggio_steps_through_a_held_chord() {
    let log = Log::default();
    let chord = [64, 60, 67].map(|key| keyed(note(0, 96, 0), key));
    let mut song = instrument_song(chord.to_vec());
    song.channels[0].voice.arp = ArpSettings {
        direction: ArpDirection::Up,
        time_ticks: 24,
        gate: 0.5,
        ..ArpSettings::default()
    };
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(150 * TICK);
    let step = 24 * TICK as u64;
    let gate = 12 * TICK as u64;
    assert_eq!(
        note_events(&log),
        [
            (0, "on", 60),
            (gate, "off", 60),
            (step, "on", 64),
            (step + gate, "off", 64),
            (2 * step, "on", 67),
            (2 * step + gate, "off", 67),
            (3 * step, "on", 60),
            (3 * step + gate, "off", 60),
        ]
    );
}

#[test]
fn a_layer_plays_live_notes_on_its_children() {
    let mut song = two_channels(Vec::new());
    song.channels[1].sample = song.channels[0].sample.clone();
    let mut layer = channel(0);
    layer.sample = None;
    layer.children = vec![0, 1];
    song.channels.push(layer);
    let mut rig = Rig::new(song);
    rig.send(EngineCommand::NoteOn {
        channel: 2,
        key: 60,
        velocity: 1.0,
    });
    assert_level(rig.left(64)[63], 2.0);
    rig.send(EngineCommand::NoteOff {
        channel: 2,
        key: 60,
    });
    let out = rig.left(AFTER_FADE + 64);
    assert_eq!(out[AFTER_FADE], 0.0);
}

#[test]
fn a_step_note_under_a_slow_arpeggio_still_plays() {
    let log = Log::default();
    let mut song = instrument_song(vec![note(0, 24, 0)]);
    song.channels[0].voice.arp = ArpSettings {
        direction: ArpDirection::Up,
        time_ticks: 96,
        ..ArpSettings::default()
    };
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(200 * TICK);
    let ons: Vec<_> = note_events(&log)
        .into_iter()
        .filter(|(_, kind, _)| *kind == "on")
        .collect();
    assert_eq!(ons, [(0, "on", 60)]);
}

#[test]
fn an_arpeggio_starts_over_on_each_pattern_loop() {
    let log = Log::default();
    let chord = [60, 64, 67].map(|key| keyed(note(0, 384, 0), key));
    let mut song = instrument_song(chord.to_vec());
    song.channels[0].voice.arp = ArpSettings {
        direction: ArpDirection::Up,
        time_ticks: 96,
        ..ArpSettings::default()
    };
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::SetPlayMode(studio_core::PlayMode::Pattern));
    rig.send(EngineCommand::Play);
    rig.left(2 * 384 * TICK + 10);
    let keys: Vec<_> = note_events(&log)
        .into_iter()
        .filter(|(_, kind, _)| *kind == "on")
        .map(|(_, _, key)| key)
        .collect();
    assert_eq!(keys, [60, 64, 67, 60, 60, 64, 67, 60, 60]);
}
