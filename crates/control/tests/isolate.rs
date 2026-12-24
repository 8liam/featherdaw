//! One mixer track heard alone: its feeders act on it but are not heard.

#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use std::sync::Arc;

use studio_control::{
    Command, NoteSpec, PatternClipSpec, RangeSpec, Response, SongRenderer, TailSpec, WriteMode,
    apply, isolate_track,
};
use studio_core::{ChannelId, MixerTrackIndex, Project, Tick};
use studio_plugin::Registry;
use studio_plugin::builtin::SYNTH_ID;

const KEYS: MixerTrackIndex = MixerTrackIndex(1);
const LEAD: MixerTrackIndex = MixerTrackIndex(2);
const RETURN: MixerTrackIndex = MixerTrackIndex(3);
const SEND: f32 = 0.25;

fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command)
        .unwrap_or_else(|error| panic!("{error}"))
        .response
}

/// A synth channel on `track`, playing one long note.
fn synth(project: &mut Project, track: MixerTrackIndex, key: u8) -> ChannelId {
    let pattern = project.patterns[0].id;
    let added = run(
        project,
        Command::AddInstrumentChannel {
            name: None,
            processor: SYNTH_ID.into(),
            mixer_track: Some(track),
            preset: None,
        },
    );
    let Response::ChannelAdded { channel, .. } = added else {
        panic!("{added:?}");
    };
    let note = NoteSpec {
        start: Tick(0),
        length: Tick(384),
        key,
        ..Default::default()
    };
    run(
        project,
        Command::WriteNotes {
            pattern,
            channel,
            notes: vec![note],
            mode: WriteMode::Add,
        },
    );
    channel
}

/// Keys that sidechain the lead, and a lead that sends to a return.
fn song() -> (Project, ChannelId) {
    let mut project = Project::new_default();
    let keys = synth(&mut project, KEYS, 40);
    synth(&mut project, LEAD, 72);
    let clip = PatternClipSpec {
        track: project.playlist.tracks[0].id,
        pattern: project.patterns[0].id,
        start: Tick(0),
        length: None,
    };
    run(
        &mut project,
        Command::PlacePatternClips { clips: vec![clip] },
    );
    for (track, to, level, sidechain) in [(KEYS, LEAD, 1.0, true), (LEAD, RETURN, SEND, false)] {
        run(
            &mut project,
            Command::SetMixerSend {
                track,
                to,
                level,
                sidechain: Some(sidechain),
            },
        );
    }
    (project, keys)
}

fn render(project: &Project) -> Vec<f32> {
    let registry = Arc::new(Registry::with_builtins());
    SongRenderer::new(project, registry, 44_100, RangeSpec::Song, TailSpec::Cut)
        .unwrap()
        .render(project)
        .unwrap()
        .samples
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

fn difference(a: &[f32], b: &[f32], gain: f32) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b * gain).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_sidechain_key_is_not_heard() {
    let (project, keys) = song();
    let lead = render(&isolate_track(&project, LEAD));
    let mut without = project.clone();
    run(&mut without, Command::DeleteChannel { channel: keys });
    let alone = render(&isolate_track(&without, LEAD));
    assert!(peak(&alone) > 0.05);
    assert!(difference(&lead, &alone, 1.0) < 1e-4);
}

#[test]
fn a_return_holds_the_send_and_not_the_dry_sound() {
    let (project, _) = song();
    let mut dry = project.clone();
    run(
        &mut dry,
        Command::SetMixerSend {
            track: LEAD,
            to: RETURN,
            level: 0.0,
            sidechain: None,
        },
    );
    let lead = render(&isolate_track(&dry, LEAD));
    let back = render(&isolate_track(&project, RETURN));
    assert!(peak(&back) > 0.01);
    assert!(difference(&back, &lead, SEND) < 1e-4);
}

#[test]
fn isolating_keeps_the_project_as_it_was() {
    let (project, _) = song();
    let before = project.clone();
    let _ = isolate_track(&project, LEAD);
    assert_eq!(project, before);
}
