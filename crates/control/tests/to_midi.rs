//! Turning audio into notes through the headless session, on audio made here.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use studio_control::*;
use studio_core::{ChannelId, ChannelKind, Edit, Note, PatternId, Project};
use studio_plugin::Registry;
use studio_plugin::builtin::{DRUMS_ID, SYNTH_ID};
use tempfile::TempDir;

const RATE: u32 = 48_000;
/// A step at 120 BPM, in seconds.
const STEP: f64 = 0.125;
/// Steps of each drum in the loop.
const KICKS: [u64; 3] = [0, 6, 8];
const SNARES: [u64; 2] = [4, 12];
const HATS: [u64; 4] = [2, 10, 14, 15];

fn write(path: &Path, samples: &[f64]) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for sample in samples {
        writer.write_sample((sample * 32_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
}

/// Half a second each of C4, D4 and E4.
fn melody() -> Vec<f64> {
    [60, 62, 64]
        .into_iter()
        .flat_map(|midi| {
            let hz = 440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0);
            (0..RATE / 2).map(move |frame| {
                let time = f64::from(frame) / f64::from(RATE);
                let edge = (time.min(0.5 - time) / 0.01).min(1.0);
                0.5 * edge * (TAU * hz * time).sin()
            })
        })
        .collect()
}

/// One bar of kick, snare and hat at 120 BPM.
fn drum_loop() -> Vec<f64> {
    let mut state = 7_u32;
    let noise: Vec<f64> = (0..RATE)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0
        })
        .collect();
    // The second difference of noise is mostly high.
    let bright = |n: usize| (noise[n + 2] - 2.0 * noise[n + 1] + noise[n]) / 4.0;
    let mut samples = vec![0.0; 2 * RATE as usize];
    let mut add = |steps: &[u64], sound: &dyn Fn(usize, f64) -> f64| {
        for step in steps {
            let start = (*step as f64 * STEP * f64::from(RATE)) as usize;
            for (offset, slot) in samples[start..].iter_mut().take(12_000).enumerate() {
                *slot += sound(offset, offset as f64 / f64::from(RATE));
            }
        }
    };
    add(&KICKS, &|_, t| {
        0.8 * (-t / 0.08).exp() * (TAU * 60.0 * t).sin()
    });
    add(&SNARES, &|n, t| {
        0.5 * (-t / 0.06).exp() * (0.7 * noise[n] + (TAU * 190.0 * t).sin())
    });
    add(&HATS, &|n, t| 0.5 * (-t / 0.03).exp() * bright(n));
    samples
}

struct Rig {
    dir: TempDir,
    session: Session,
}

impl Rig {
    fn new() -> Self {
        let mut rig = Self {
            dir: TempDir::new().unwrap(),
            session: Session::new(Arc::new(Registry::with_builtins())),
        };
        rig.command(json!({"op": "set_tempo", "bpm": 120.0}));
        rig
    }

    fn file(&self, name: &str, samples: &[f64]) -> PathBuf {
        let path = self.dir.path().join(name);
        write(&path, samples);
        path
    }

    fn command(&mut self, command: Value) -> Response {
        let command = serde_json::from_value(command).unwrap();
        self.session
            .handle(RequestPayload::Command(command))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    fn try_convert(&mut self, spec: Value) -> Result<Response, ControlError> {
        let spec = serde_json::from_value(spec).unwrap();
        self.session
            .handle(RequestPayload::Session(SessionCommand::AudioToMidi(spec)))
    }

    fn convert(&mut self, spec: Value) -> (PatternId, Vec<MidiPartView>) {
        match self.try_convert(spec) {
            Ok(Response::AudioToMidi { pattern, parts }) => (pattern, parts),
            other => panic!("unexpected {other:?}"),
        }
    }

    fn project(&self) -> &Project {
        self.session.project()
    }

    fn notes(&self, pattern: PatternId, channel: ChannelId) -> Vec<Note> {
        let lane = self.project().pattern(pattern).unwrap().lane(channel);
        lane.map(|lane| lane.notes.clone()).unwrap_or_default()
    }

    /// Start, length and key of each note.
    fn view(&self, pattern: PatternId, channel: ChannelId) -> Vec<(u64, u64, u8)> {
        self.notes(pattern, channel)
            .iter()
            .map(|note| (note.start.0, note.length.0, note.key))
            .collect()
    }

    fn channel(&self, name: &str) -> ChannelId {
        let mut channels = self.project().channels.iter();
        channels.find(|channel| channel.name == name).unwrap().id
    }
}

fn from_file(path: &Path) -> Value {
    json!({"from": "file", "path": path})
}

#[test]
fn a_melody_becomes_a_new_pattern_on_a_synth() {
    let mut rig = Rig::new();
    let path = rig.file("Lead.wav", &melody());
    let before = rig.project().clone();
    let (pattern, parts) = rig.convert(json!({"source": from_file(&path), "mode": "melodic"}));
    let [part] = parts.as_slice() else {
        panic!("{parts:?}");
    };
    assert_eq!((part.low, part.high, part.notes), (60, 64, 3));
    assert_eq!(part.drum, None);
    let notes = rig.view(pattern, part.channel);
    let keys: Vec<u8> = notes.iter().map(|note| note.2).collect();
    assert_eq!(keys, [60, 62, 64]);
    // Within 10 ms, which is under 2 ticks at 120 BPM.
    for ((start, length, _), wanted) in notes.iter().zip([0_u64, 96, 192]) {
        assert!(start.abs_diff(wanted) <= 2, "{notes:?}");
        assert!(length.abs_diff(96) <= 4, "{notes:?}");
    }
    assert_eq!(rig.project().pattern(pattern).unwrap().name, "Lead");
    let channel = rig.project().channel(part.channel).unwrap();
    assert_eq!(channel.name, "Lead");
    assert_eq!(channel.processor().unwrap().processor.as_str(), SYNTH_ID);
    rig.session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert_eq!(rig.project().channels, before.channels);
    assert_eq!(rig.project().patterns, before.patterns);
}

#[test]
fn a_target_pattern_is_added_to_quantized_and_snapped() {
    let mut rig = Rig::new();
    let path = rig.file("Lead.wav", &melody());
    let pattern = rig.project().patterns[0].id;
    let channel = rig.channel("Kick");
    let spec = |extra: Value| {
        let mut spec = json!({"source": from_file(&path), "mode": "melodic",
                              "pattern": pattern, "channel": channel, "grid": 48});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        spec
    };
    let (channels, patterns) = (rig.project().channels.len(), rig.project().patterns.len());
    let (written, _) = rig.convert(spec(json!({})));
    assert_eq!(written, pattern);
    let straight = [(0, 96, 60), (96, 96, 62), (192, 96, 64)];
    assert_eq!(rig.view(pattern, channel), straight);
    rig.convert(spec(json!({})));
    assert_eq!(rig.view(pattern, channel).len(), 6);
    // C minor has no E: it goes to the nearest key.
    rig.convert(spec(json!({"replace": true, "scale": "minor", "root": 0})));
    let snapped = rig.view(pattern, channel);
    assert_eq!(snapped, [(0, 96, 60), (96, 96, 62), (192, 96, 63)]);
    assert_eq!(rig.project().channels.len(), channels);
    assert_eq!(rig.project().patterns.len(), patterns);
}

#[test]
fn a_clip_converts_in_step_with_what_it_plays() {
    let mut rig = Rig::new();
    let path = rig.file("Lead.wav", &melody());
    let track = rig.project().playlist.tracks[0].id;
    let Response::AudioClipPlaced { clip, .. } = rig.command(json!({
        "op": "place_audio_clip", "track": track, "start": 768, "sample": path
    })) else {
        panic!("no clip");
    };
    let clip_edit = |rig: &Rig, change: &dyn Fn(&mut studio_core::Clip)| {
        let mut clip = *rig.project().clip(clip).unwrap();
        change(&mut clip);
        Edit::ReplaceClips { clips: vec![clip] }
    };
    // Starts on the D and stops before the E ends.
    let edit = clip_edit(&rig, &|clip| {
        clip.length = studio_core::Tick(144);
        if let studio_core::ClipSource::Audio { offset_frames, .. } = &mut clip.source {
            *offset_frames = 24_000;
        }
    });
    let mut project = rig.project().clone();
    studio_core::apply(&mut project, edit).unwrap();
    let spec: AudioToMidiSpec = serde_json::from_value(json!({
        "source": {"from": "clip", "clip": clip}, "mode": "melodic", "grid": 24
    }))
    .unwrap();
    let plan = plan_audio_to_midi(&project, &spec).unwrap();
    let Response::AudioToMidi { pattern, parts } = plan.apply(&mut project).unwrap().response
    else {
        panic!("not converted");
    };
    let lane = project.pattern(pattern).unwrap().lane(parts[0].channel);
    let notes: Vec<_> = lane
        .unwrap()
        .notes
        .iter()
        .map(|note| (note.start.0, note.length.0, note.key))
        .collect();
    assert_eq!(notes, [(0, 96, 62), (96, 48, 64)]);

    let edit = clip_edit(&rig, &|clip| {
        if let studio_core::ClipSource::Audio { audio, .. } = &mut clip.source {
            audio.reverse = true;
        }
    });
    studio_core::apply(&mut project, edit).unwrap();
    let error = plan_audio_to_midi(&project, &spec).unwrap_err();
    assert!(matches!(
        error,
        ControlError::Edit(studio_core::EditError::ReversedClip(_))
    ));
}

#[test]
fn a_loop_becomes_the_steps_of_the_drum_channels() {
    let mut rig = Rig::new();
    let path = rig.file("Beat.wav", &drum_loop());
    let [kick, snare, hat] = drum_channels(rig.project()).map(Option::unwrap);
    let (pattern, parts) = rig.convert(json!({
        "source": from_file(&path), "mode": "drums",
        "kick": {"channel": kick}, "snare": {"channel": snare}, "hat": {"channel": hat}
    }));
    assert_eq!(parts.len(), 3);
    for (channel, steps) in [
        (kick, KICKS.as_slice()),
        (snare, SNARES.as_slice()),
        (hat, HATS.as_slice()),
    ] {
        let notes = rig.notes(pattern, channel);
        assert!(studio_core::rack::plain_lane(&notes), "{notes:?}");
        let ChannelKind::Sampler { root_key, .. } = rig.project().channel(channel).unwrap().kind
        else {
            panic!("not a sampler");
        };
        let wanted: Vec<_> = steps.iter().map(|step| (step * 24, 24, root_key)).collect();
        assert_eq!(rig.view(pattern, channel), wanted);
    }
}

#[test]
fn a_loop_without_targets_gets_a_drum_synth() {
    let mut rig = Rig::new();
    let path = rig.file("Beat.wav", &drum_loop());
    let (pattern, parts) = rig.convert(json!({
        "source": from_file(&path), "mode": "drums", "hat": {"key": 46}
    }));
    let kit = parts[0].channel;
    assert!(parts.iter().all(|part| part.channel == kit));
    let found: Vec<_> = parts
        .iter()
        .map(|part| (part.drum.unwrap(), part.low, part.notes))
        .collect();
    assert_eq!(
        found,
        [
            (DrumPartView::Kick, 36, KICKS.len()),
            (DrumPartView::Snare, 38, SNARES.len()),
            (DrumPartView::Hat, 46, HATS.len()),
        ]
    );
    let channel = rig.project().channel(kit).unwrap();
    assert_eq!(channel.processor().unwrap().processor.as_str(), DRUMS_ID);
    let total = KICKS.len() + SNARES.len() + HATS.len();
    assert_eq!(rig.notes(pattern, kit).len(), total);
}

#[test]
fn bad_requests_change_nothing() {
    let mut rig = Rig::new();
    let path = rig.file("Lead.wav", &melody());
    let quiet = rig.file("Quiet.wav", &vec![0.0; RATE as usize]);
    let before = rig.project().clone();
    for (extra, message) in [
        (json!({"voices": 9}), "voices 9 is outside 1..=8"),
        (json!({"grid": 2000}), "grid 2000 is outside"),
        (json!({"min_note_ms": 5}), "min_note_ms 5"),
        (json!({"root": 12}), "root 12"),
        (json!({"kick": {"key": 200}}), "key 200"),
        (json!({"pattern": 9999}), "9999"),
        (json!({"channel": 9999}), "9999"),
        (json!({"source": from_file(&quiet)}), "no notes were found"),
    ] {
        let mut spec = json!({"source": from_file(&path), "mode": "melodic"});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let error = rig.try_convert(spec).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
    assert_eq!(rig.project(), &before);
}
