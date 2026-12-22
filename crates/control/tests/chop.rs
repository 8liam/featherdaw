//! Chopping and resampling through the headless session, on audio made here.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_control::*;
use studio_core::{ChannelId, ClipSource, PatternId, Tick};
use studio_plugin::Registry;
use studio_plugin::builtin::{SLICER_ID, SlicerLoop};
use tempfile::TempDir;

const RATE: u32 = 48_000;
const BAR: u64 = 384;

/// Start, seconds and MIDI note of each sung syllable: C3, E3, G3 and E3.
const SYLLABLES: [(f64, f64, u8); 4] = [
    (0.10, 0.20, 48),
    (0.40, 0.25, 52),
    (0.80, 0.30, 55),
    (1.30, 0.40, 52),
];

/// A synthesized voice: buzzing tones with soft edges and pauses.
fn write_voice(dir: &Path) -> PathBuf {
    let path = dir.join("Voice.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let rate = f64::from(RATE);
    let mut samples = vec![0.0_f64; 2 * RATE as usize];
    for (start, length, midi) in SYLLABLES {
        let hz = 440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0);
        for offset in 0..(length * rate) as usize {
            let time = offset as f64 / rate;
            let edge = (time.min(length - time) / 0.012).min(1.0);
            let tone: f64 = (1..=6)
                .map(|n| {
                    (std::f64::consts::TAU * hz * f64::from(n) * time).sin() / f64::from(n * n)
                })
                .sum();
            samples[(start * rate) as usize + offset] = 0.4 * edge * tone;
        }
    }
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for sample in samples {
        writer.write_sample((sample * 32_000.0) as i16).unwrap();
    }
    writer.finalize().unwrap();
    path
}

struct Rig {
    dir: TempDir,
    session: Session,
    voice: PathBuf,
}

impl Rig {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let voice = write_voice(dir.path());
        let mut rig = Self {
            session: Session::new(Arc::new(Registry::with_builtins())),
            voice,
            dir,
        };
        rig.command(Command::SetTempo { bpm: 120.0 });
        rig
    }

    fn try_session(&mut self, command: SessionCommand) -> Result<Response, ControlError> {
        self.session.handle(RequestPayload::Session(command))
    }

    fn session(&mut self, command: SessionCommand) -> Response {
        self.try_session(command)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    fn command(&mut self, command: Command) -> Response {
        self.session
            .handle(RequestPayload::Command(command))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    fn file(&self) -> AudioSourceSpec {
        AudioSourceSpec::File {
            path: self.voice.clone(),
        }
    }

    /// Chops the voice as the JSON fields in `extra` ask.
    fn chop_spec(&self, extra: serde_json::Value) -> ChopAudioSpec {
        let mut spec = serde_json::json!({"source": self.file()});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(spec).unwrap()
    }

    fn chop(&mut self, extra: serde_json::Value) -> (ChannelId, Vec<ChopSliceView>) {
        let spec = self.chop_spec(extra);
        match self.session(SessionCommand::ChopAudio(spec)) {
            Response::AudioChopped {
                channel, slices, ..
            } => (channel, slices),
            other => panic!("unexpected {other:?}"),
        }
    }

    fn write(&mut self, channel: ChannelId, extra: serde_json::Value) -> (PatternId, Vec<usize>) {
        let mut spec = serde_json::json!({"op": "chop_pattern", "channel": channel});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        match self.command(serde_json::from_value(spec).unwrap()) {
            Response::ChopsWritten {
                pattern, slices, ..
            } => (pattern, slices),
            other => panic!("unexpected {other:?}"),
        }
    }

    fn place(&mut self, pattern: PatternId, row: usize, start: u64) {
        let track = self.session.project().playlist.tracks[row].id;
        self.command(Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick(start),
                length: None,
            }],
        });
    }

    fn resample(&self, extra: serde_json::Value) -> SessionCommand {
        let mut spec = serde_json::json!({"op": "resample", "dir": self.dir.path().join("Bounce")});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(spec).unwrap()
    }

    fn undo(&mut self) {
        self.session(SessionCommand::Undo);
    }
}

fn read(path: &Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).unwrap();
    let channels = usize::from(reader.spec().channels);
    let all: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
    all.into_iter().step_by(channels).collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

#[test]
fn analysis_finds_the_syllables_and_their_notes() {
    let mut rig = Rig::new();
    let spec = AnalyzeAudioSpec {
        source: rig.file(),
        slicing: SliceSpec::Syllables {
            sensitivity: None,
            min_length_ms: None,
        },
    };
    let Response::AudioAnalyzed(found) = rig.session(SessionCommand::AnalyzeAudio(spec)) else {
        panic!("not analyzed");
    };
    assert_eq!(found.sample_rate, RATE);
    assert_eq!((found.start, found.end), (0.0, 2.0));
    assert!(found.peak_db < 0.0 && found.lufs.is_some());
    assert!(found.onsets.len() >= SYLLABLES.len(), "{:?}", found.onsets);
    let notes: Vec<_> = found.segments.iter().map(|segment| segment.note).collect();
    assert_eq!(notes, SYLLABLES.map(|(_, _, note)| Some(note)));
    for (segment, (start, length, _)) in found.segments.iter().zip(SYLLABLES) {
        assert!((segment.start - start).abs() < 0.03, "{segment:?}");
        assert!((segment.end - start - length).abs() < 0.03, "{segment:?}");
        assert!(segment.db > -30.0);
    }
    assert!(!rig.session.project().playlist.clips.iter().any(|_| true));
}

#[test]
fn chopping_sets_slices_up_and_reloading_starts_them_over() {
    let mut rig = Rig::new();
    let (channel, slices) = rig.chop(serde_json::json!({
        "slices": [{"gain": 0.8}, {"slice": 1, "reverse": true, "semitones": -5, "fade_out_ms": 40}]
    }));
    let keys: Vec<_> = slices.iter().map(|slice| slice.key).collect();
    assert_eq!(keys, [Some(60), Some(61), Some(62), Some(63)]);
    let config = |rig: &Rig| {
        let project = rig.session.project();
        project
            .channel(channel)
            .unwrap()
            .processor()
            .unwrap()
            .clone()
    };
    let first = config(&rig);
    assert_eq!(first.processor.as_str(), SLICER_ID);
    // Two slices with a gain of 0.8 each; the second also has three more.
    assert_eq!(first.state.params.len(), 4 + 3, "{:?}", first.state.params);
    assert_eq!(
        rig.session.project().channel(channel).unwrap().name,
        "Voice chops"
    );

    rig.chop(serde_json::json!({
        "channel": channel,
        "slicing": {"mode": "ranges", "ranges_secs": [[0.4, 0.65], [0.1, 0.3]]},
        "keep_formants": true
    }));
    let second = config(&rig);
    assert_eq!(second.state.params.len(), 1, "only Chop Mode is left");
    let layout = SlicerLoop::from_blob(&second.state.blob).unwrap();
    assert_eq!(layout.starts, [4_800, 19_200]);
    assert_eq!(layout.ends, [14_400, 31_200]);
    rig.undo();
    assert_eq!(config(&rig), first);
    rig.undo();
    assert!(rig.session.project().channel(channel).is_none());
}

#[test]
fn slices_land_on_their_own_notes() {
    let mut rig = Rig::new();
    let (channel, slices) = rig.chop(serde_json::json!({"keys": "pitch"}));
    let keys: Vec<_> = slices.iter().filter_map(|slice| slice.key).collect();
    // The second E3 takes a free neighbour.
    assert_eq!(keys[..3], [48, 52, 55]);
    assert!([51, 53].contains(&keys[3]), "{keys:?}");
    let project = rig.session.project();
    let config = project.channel(channel).unwrap().processor().unwrap();
    let layout = SlicerLoop::from_blob(&config.state.blob).unwrap();
    let last = layout.keys.iter().find(|key| key.slice == 3).unwrap();
    assert!((last.cents.abs() - 100).abs() < 10, "{last:?}");
}

#[test]
fn bad_requests_change_nothing() {
    let mut rig = Rig::new();
    let steps = rig.session.project().clone();
    for (extra, message) in [
        (
            serde_json::json!({"slices": [{"slice": 9}]}),
            "slice 9 does not exist",
        ),
        (
            serde_json::json!({"slices": [{}, {"stretch": 9}]}),
            "slices[1]: slicing stretch 9",
        ),
        (serde_json::json!({"mixer_track": 900}), "900"),
        (
            serde_json::json!({"slicing": {"mode": "ranges", "ranges_secs": [[1.0, 0.5]]}}),
            "slice 1..0.5 s",
        ),
        (
            serde_json::json!({"slicing": {"mode": "ranges", "ranges_secs": [[0.5, 1.0], [0.5, 0.7]]}}),
            "two slices start at 0.5",
        ),
    ] {
        let spec = rig.chop_spec(extra);
        let error = rig
            .try_session(SessionCommand::ChopAudio(spec))
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
    assert_eq!(rig.session.project(), &steps);
    let (channel, _) = rig.chop(serde_json::json!({}));
    for (extra, message) in [
        (serde_json::json!({"rhythm": [0, 96, 48]}), "rhythm tick 48"),
        (
            serde_json::json!({"rhythm": [0], "grid": 24}),
            "either grid or rhythm",
        ),
        (
            serde_json::json!({"rolls": [{"hit": 4, "repeats": 2}]}),
            "hit 4 does not exist",
        ),
        (
            serde_json::json!({"order": {"mode": "sequence", "slices": [7]}}),
            "slice 7",
        ),
        (
            serde_json::json!({"order": {"mode": "sequence", "slices": []}}),
            "at least one slice",
        ),
        (serde_json::json!({"pitches": [40]}), "pitches 40"),
    ] {
        let mut spec = serde_json::json!({"op": "chop_pattern", "channel": channel});
        spec.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let command: Command = serde_json::from_value(spec).unwrap();
        let error = rig
            .session
            .handle(RequestPayload::Command(command))
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn a_chop_pattern_makes_its_own_pattern() {
    let mut rig = Rig::new();
    let (channel, _) = rig.chop(serde_json::json!({}));
    let (pattern, slices) = rig.write(
        channel,
        serde_json::json!({
            "order": {"mode": "sequence", "slices": [2, 0, 3]},
            "length": BAR,
            "rolls": [{"hit": 7, "repeats": 4, "step": 12, "semitones": 2}]
        }),
    );
    assert_eq!(slices, [2, 0, 3, 2, 0, 3, 2, 0]);
    let project = rig.session.project();
    let written = project.pattern(pattern).unwrap();
    assert_eq!(written.length_ticks(project.time_signature), Tick(BAR));
    let notes = &written.lane(channel).unwrap().notes;
    assert_eq!(notes.len(), 7 + 4);
    // The roll climbs, so its repeats get keys of their own.
    let keys: Vec<u8> = notes[7..].iter().map(|note| note.key).collect();
    assert_eq!(keys, [60, 64, 65, 66]);
    rig.undo();
    assert!(rig.session.project().pattern(pattern).is_none());
}

#[test]
fn resampling_a_channel_replaces_only_its_part_of_a_pattern() {
    let mut rig = Rig::new();
    let (first, _) = rig.chop(serde_json::json!({"mixer_track": 3}));
    let (second, _) = rig.chop(serde_json::json!({}));
    let (pattern, _) = rig.write(first, serde_json::json!({"length": 2 * BAR}));
    rig.write(
        second,
        serde_json::json!({"pattern": pattern, "length": 2 * BAR}),
    );
    rig.place(pattern, 0, 0);
    let before = rig.session.project().clone();

    let command = rig.resample(serde_json::json!({
        "source": {"from": "channel", "channel": first},
        "range": {"ticks": {"start": BAR, "end": 2 * BAR}},
        "mode": "replace",
        "name": "Chops: take/1"
    }));
    let Response::Resampled {
        path,
        seconds,
        peak,
        clip,
        track,
        replaced,
        ..
    } = rig.session(command)
    else {
        panic!("not resampled");
    };
    assert_eq!(path.file_name().unwrap(), "Chops_ take_1 1.wav");
    assert!((seconds - 2.0).abs() < 1e-3, "{seconds}");
    assert!(peak > 0.1);
    assert!(rms(&read(&path)) > 0.01);
    assert_eq!(replaced.len(), 1);

    let project = rig.session.project();
    let mut clips = project.playlist.clips.clone();
    clips.sort_by_key(|clip| (clip.start, clip.id));
    assert_eq!(clips.len(), 3, "{clips:?}");
    let ClipSource::Pattern { pattern: left, .. } = clips[0].source else {
        panic!("{clips:?}");
    };
    assert_eq!((left, clips[0].length), (pattern, Tick(BAR)));
    // The rest plays a copy that kept only the other channel, from bar 2.
    let ClipSource::Pattern {
        pattern: right,
        offset,
    } = clips[1].source
    else {
        panic!("{clips:?}");
    };
    assert_eq!((clips[1].start, offset), (Tick(BAR), Tick(BAR)));
    let copy = project.pattern(right).unwrap();
    assert!(copy.lane(first).is_none() && copy.lane(second).is_some());
    let audio = project.clip(clip.unwrap()).unwrap();
    assert_eq!((audio.start, audio.length), (Tick(BAR), Tick(BAR)));
    assert_eq!(Some(audio.track), track);
    assert_ne!(audio.track, clips[1].track);

    rig.undo();
    assert_eq!(rig.session.project().playlist, before.playlist);
    assert_eq!(rig.session.project().patterns, before.patterns);
}

#[test]
fn a_replaced_mixer_track_sounds_as_it_did() {
    let mut rig = Rig::new();
    let (channel, _) = rig.chop(serde_json::json!({"mixer_track": 2}));
    let (pattern, _) = rig.write(channel, serde_json::json!({"length": BAR}));
    rig.place(pattern, 0, 0);
    let song = |rig: &mut Rig, name: &str| {
        let path = rig.dir.path().join(name);
        rig.session(
            serde_json::from_value(serde_json::json!({
                "op": "render", "path": path, "bit_depth": "float32", "tail": "cut"
            }))
            .unwrap(),
        );
        read(&path)
    };
    let before = song(&mut rig, "before.wav");
    let command = rig.resample(serde_json::json!({
        "source": {"from": "mixer_track", "track": 2}, "mode": "replace"
    }));
    let Response::Resampled {
        track, replaced, ..
    } = rig.session(command)
    else {
        panic!("not resampled");
    };
    assert_eq!(replaced.len(), 1);
    let project = rig.session.project();
    assert_eq!(project.playlist.clips.len(), 1);
    // Nothing else is left there, so the audio takes the clip's place.
    assert_eq!(track, Some(project.playlist.tracks[0].id));
    let after = song(&mut rig, "after.wav");
    // The clip fades over its last few milliseconds, so stop short of them.
    let error: Vec<f32> = (0..before.len() - 1_000)
        .map(|frame| before[frame] - after[frame])
        .collect();
    assert!(rms(&before) > 0.01);
    assert!(
        rms(&error) < 1e-4 * rms(&before),
        "{} of {}",
        rms(&error),
        rms(&before)
    );
}

#[test]
fn a_resample_can_be_chopped_again() {
    let mut rig = Rig::new();
    let (channel, _) = rig.chop(serde_json::json!({}));
    let (pattern, _) = rig.write(channel, serde_json::json!({"length": BAR, "grid": 96}));
    rig.place(pattern, 0, 0);
    let clips = rig.session.project().playlist.clips.len();
    let command = rig.resample(serde_json::json!({"source": {"from": "song"}, "mode": "file"}));
    let Response::Resampled { path, clip, .. } = rig.session(command) else {
        panic!("not resampled");
    };
    assert_eq!(clip, None);
    assert_eq!(rig.session.project().playlist.clips.len(), clips);
    rig.voice = path;
    let (_, slices) = rig.chop(serde_json::json!({"slicing": {"mode": "grid", "slices": 4}}));
    assert_eq!(slices.len(), 4);

    let command = rig.resample(serde_json::json!({"source": {"from": "song"}}));
    let Response::Resampled {
        clip: Some(clip), ..
    } = rig.session(command)
    else {
        panic!("not placed");
    };
    // The placed clip is a source too: the part it plays.
    let spec = AnalyzeAudioSpec {
        source: AudioSourceSpec::Clip { clip },
        slicing: SliceSpec::Grid { slices: 2 },
    };
    let Response::AudioAnalyzed(found) = rig.session(SessionCommand::AnalyzeAudio(spec)) else {
        panic!("not analyzed");
    };
    assert!((found.end - 2.0).abs() < 0.01, "{found:?}");
    assert_eq!(found.segments.len(), 2);
}

#[test]
fn a_clip_is_read_only_where_it_plays() {
    let mut rig = Rig::new();
    let track = rig.session.project().playlist.tracks[0].id;
    let Response::AudioClipPlaced { clip, .. } = rig.command(Command::PlaceAudioClip {
        track,
        sample: rig.voice.clone(),
        start: Tick::ZERO,
        length: None,
        mixer_track: None,
    }) else {
        panic!("not placed");
    };
    // The first second: two syllables and most of the third.
    rig.command(Command::ResizeClips {
        resizes: vec![ClipResize {
            clip,
            length: Tick(192),
        }],
    });
    let spec = ChopAudioSpec {
        source: AudioSourceSpec::Clip { clip },
        ..rig.chop_spec(serde_json::json!({}))
    };
    let Response::AudioChopped { slices, .. } = rig.session(SessionCommand::ChopAudio(spec)) else {
        panic!("not chopped");
    };
    assert_eq!(slices.len(), 3);
    assert!(slices.iter().all(|slice| slice.end <= 1.0), "{slices:?}");
}

#[test]
fn impossible_resamples_write_nothing() {
    let mut rig = Rig::new();
    let (channel, _) = rig.chop(serde_json::json!({}));
    let (pattern, _) = rig.write(channel, serde_json::json!({"length": BAR}));
    rig.place(pattern, 0, 0);
    let before = rig.session.project().clone();
    for (extra, message) in [
        (
            serde_json::json!({"source": {"from": "mixer_track", "track": 0}}),
            "master",
        ),
        (
            serde_json::json!({"source": {"from": "mixer_track", "track": 5}, "mode": "replace"}),
            "nothing to replace",
        ),
        (
            serde_json::json!({"source": {"from": "song"},
                "range": {"ticks": {"start": 50, "end": 50}}}),
            "50",
        ),
        (
            serde_json::json!({"source": {"from": "channel", "channel": 99}}),
            "99",
        ),
    ] {
        let command = rig.resample(extra);
        let error = rig.try_session(command).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
    assert!(!rig.dir.path().join("Bounce").exists());
    assert_eq!(rig.session.project(), &before);
}

#[test]
fn a_voice_splits_into_tones_and_noise() {
    let mut rig = Rig::new();
    let output = rig.dir.path().join("Tones.wav");
    let spec = serde_json::json!({
        "op": "edit_audio_file",
        "source": rig.voice,
        "output": output,
        "ops": [{"op": "isolate", "part": "harmonic"}]
    });
    rig.session(serde_json::from_value(spec).unwrap());
    // Held tones are nearly all there is.
    let (tones, voice) = (read(&output), {
        let mut reader = hound::WavReader::open(&rig.voice).unwrap();
        let samples: Vec<f32> = reader
            .samples::<i16>()
            .map(|sample| f32::from(sample.unwrap()) / 32_768.0)
            .collect();
        samples
    });
    assert_eq!(tones.len(), voice.len());
    assert!(rms(&tones) > 0.8 * rms(&voice), "{}", rms(&tones));
    let spec = serde_json::json!({
        "op": "edit_audio_file",
        "source": rig.voice,
        "output": rig.dir.path().join("Side.wav"),
        "ops": [{"op": "isolate", "part": "side"}]
    });
    let error = rig
        .try_session(serde_json::from_value(spec).unwrap())
        .unwrap_err();
    assert!(error.to_string().contains("stereo"), "{error}");
}
