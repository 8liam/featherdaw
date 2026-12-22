//! A small song built only through `apply`, saved and loaded with the
//! project IO, then rendered.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_control::*;
use studio_core::{ChannelId, MixerTrackIndex, PatternId, PlaylistTrackId, Project, Tick};
use studio_engine::LevelMode;
use studio_plugin::Registry;
use studio_plugin::builtin::{CONVOLVER_ID, PRISM_ID, REVERB_ID, SYNTH_ID};
use studio_project::{load_project, save_project};

const RATE: u32 = 48_000;
const BAR: u64 = 384;
const STEP: u64 = 24;

fn write_wav(dir: &Path, name: &str, seconds: f32, hz: f32) -> PathBuf {
    let path = dir.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    let frames = (seconds * RATE as f32) as u32;
    for frame in 0..frames {
        let phase = frame as f32 * hz * std::f32::consts::TAU / RATE as f32;
        writer
            .write_sample((phase.sin() * 20_000.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    path
}

fn run(project: &mut Project, command: Command) -> Response {
    apply(project, command)
        .unwrap_or_else(|error| panic!("{error}"))
        .response
}

fn snapshot(project: &Project) -> Snapshot {
    match query(project, Query::Snapshot).unwrap() {
        Response::Snapshot(snapshot) => snapshot,
        other => panic!("unexpected {other:?}"),
    }
}

struct Song {
    project: Project,
    drums: PatternId,
    kick: ChannelId,
    lead: ChannelId,
}

fn channels(project: &mut Project, kick_wav: &Path) -> (ChannelId, ChannelId) {
    let Response::ChannelAdded { channel: kick, .. } = run(
        project,
        Command::AddSamplerChannel {
            name: Some("Big kick".into()),
            sample: kick_wav.to_path_buf(),
            mixer_track: Some(MixerTrackIndex(1)),
            root_key: None,
        },
    ) else {
        panic!("kick");
    };
    let Response::ChannelAdded { channel: lead, .. } = run(
        project,
        Command::AddInstrumentChannel {
            name: Some("Lead".into()),
            processor: SYNTH_ID.into(),
            mixer_track: Some(MixerTrackIndex(2)),
            preset: None,
        },
    ) else {
        panic!("lead");
    };
    (kick, lead)
}

fn patterns(project: &mut Project, kick: ChannelId, lead: ChannelId) -> PatternId {
    let Response::PatternCreated { pattern } = run(
        project,
        Command::CreatePattern {
            name: Some("Drums".into()),
            color: Some("#aa3300".parse().unwrap()),
            length_steps: Some(16),
            index: None,
        },
    ) else {
        panic!("pattern");
    };
    run(
        project,
        Command::SetSteps {
            pattern,
            channel: kick,
            steps: [true, false, false, false].repeat(4),
            velocity: Some(1.0),
        },
    );
    let notes = [60, 64, 67, 72]
        .iter()
        .enumerate()
        .map(|(index, key)| NoteSpec {
            start: Tick(index as u64 * 4 * STEP),
            length: Tick(3 * STEP),
            key: *key,
            velocity: Some(0.7),
            pan: None,
            ..Default::default()
        })
        .collect();
    run(
        project,
        Command::WriteNotes {
            pattern,
            channel: lead,
            notes,
            mode: WriteMode::Add,
        },
    );
    pattern
}

fn arrange(project: &mut Project, pattern: PatternId, loop_wav: &Path) -> PlaylistTrackId {
    let tracks: Vec<PlaylistTrackId> = project.playlist.tracks.iter().map(|t| t.id).collect();
    let clips = (0..2)
        .map(|bar| PatternClipSpec {
            track: tracks[0],
            pattern,
            start: Tick(bar * BAR),
            length: None,
        })
        .collect();
    run(project, Command::PlacePatternClips { clips });
    let Response::AudioClipPlaced { length, .. } = run(
        project,
        Command::PlaceAudioClip {
            track: tracks[1],
            sample: loop_wav.to_path_buf(),
            start: Tick(BAR),
            length: None,
            mixer_track: Some(MixerTrackIndex(3)),
        },
    ) else {
        panic!("audio clip");
    };
    // One second at 120 bpm is two beats.
    assert_eq!(length, Tick(2 * 96));
    tracks[2]
}

fn mix(project: &mut Project, kick: ChannelId, automation_track: PlaylistTrackId) {
    run(
        project,
        Command::SetMixerTrack {
            track: MixerTrackIndex(1),
            setting: MixerSetting::Volume(0.8),
        },
    );
    run(
        project,
        Command::SetMixerTrack {
            track: MixerTrackIndex(2),
            setting: MixerSetting::Pan(-0.3),
        },
    );
    let Response::EffectAdded { slot } = run(
        project,
        Command::AddEffect {
            track: MixerTrackIndex(2),
            processor: REVERB_ID.into(),
            index: None,
        },
    ) else {
        panic!("effect");
    };
    run(
        project,
        Command::SetEffect {
            slot,
            setting: EffectSetting::Mix(0.3),
        },
    );
    let point = |time, value| PointSpec {
        time: Tick(time),
        value,
        curve: None,
        tension: None,
    };
    run(
        project,
        Command::CreateAutomation {
            name: Some("Kick fade".into()),
            target: AutomationTargetSpec::ChannelVolume { channel: kick },
            points: vec![point(0, 0.8), point(2 * BAR, 0.4)],
            place: Some(ClipPlacement {
                track: automation_track,
                start: Tick::ZERO,
            }),
            pattern: None,
        },
    );
}

/// A convolver on insert 1 playing `impulse` at a longer stretch.
fn convolve(project: &mut Project, impulse: &Path) {
    let Response::EffectAdded { slot } = run(
        project,
        Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: CONVOLVER_ID.into(),
            index: None,
        },
    ) else {
        panic!("effect");
    };
    run(
        project,
        Command::SetEffectImpulse {
            slot,
            file: Some(impulse.to_path_buf()),
            stretch: Some(1.5),
        },
    );
}

/// A Prism channel with its own wavetable on oscillator B only.
fn prism(project: &mut Project, table: &Path) {
    let Response::ChannelAdded { channel, .. } = run(
        project,
        Command::AddInstrumentChannel {
            name: Some("Prism".into()),
            processor: PRISM_ID.into(),
            mixer_track: None,
            preset: None,
        },
    ) else {
        panic!("channel");
    };
    run(
        project,
        Command::SetChannel {
            channel,
            setting: ChannelSetting::PrismWavetable(PrismWavetableSpec {
                oscillator: PrismOscillator::B,
                file: Some(table.to_path_buf()),
            }),
        },
    );
}

fn build(dir: &Path) -> Song {
    let kick_wav = write_wav(dir, "kick.wav", 0.2, 60.0);
    let loop_wav = write_wav(dir, "pad loop.wav", 1.0, 220.0);
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: 120.0 });
    run(
        &mut project,
        Command::SetTimeSignature {
            numerator: 4,
            denominator: 4,
        },
    );
    run(
        &mut project,
        Command::SetMpe {
            mode: Some(MpeModeSpec::Lower),
            members: Some(5),
            bend_range: None,
        },
    );
    let (kick, lead) = channels(&mut project, &kick_wav);
    let drums = patterns(&mut project, kick, lead);
    let automation_track = arrange(&mut project, drums, &loop_wav);
    mix(&mut project, kick, automation_track);
    convolve(&mut project, &kick_wav);
    prism(&mut project, &loop_wav);
    Song {
        project,
        drums,
        kick,
        lead,
    }
}

#[test]
fn song_built_with_commands_survives_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let file = dir.path().join("song.osp");
    save_project(&song.project, &file).expect("save");
    let loaded = load_project(&file).expect("load");
    assert!(loaded.missing_samples.is_empty());
    assert_eq!(snapshot(&loaded.project), snapshot(&song.project));

    let again = dir.path().join("again.osp");
    save_project(&loaded.project, &again).expect("save again");
    assert_eq!(
        std::fs::read(&file).unwrap(),
        std::fs::read(&again).unwrap()
    );

    let summary = snapshot(&loaded.project);
    let drums = summary
        .patterns
        .iter()
        .find(|p| p.id == song.drums)
        .unwrap();
    let kick_lane = drums.lanes.iter().find(|l| l.channel == song.kick).unwrap();
    assert_eq!(kick_lane.steps.as_deref(), Some("x...x...x...x..."));
    let lead_lane = drums.lanes.iter().find(|l| l.channel == song.lead).unwrap();
    assert_eq!(lead_lane.key_range, Some((60, 72)));
    assert_eq!(summary.info.song_length, Tick(2 * BAR));
    let mixer: Vec<u16> = summary.mixer.iter().map(|m| m.index.0).collect();
    assert_eq!(mixer, [0, 1, 2, 3]);
    assert_eq!(summary.automation.len(), 1);
    let prism = loaded
        .project
        .channels
        .iter()
        .find(|channel| channel.name == "Prism")
        .and_then(|channel| channel.processor())
        .unwrap();
    let tables = studio_plugin::builtin::PrismWavetables::from_blob(&prism.state.blob).unwrap();
    assert_eq!(tables.a, None);
    assert!(tables.b.unwrap().ends_with("pad loop.wav"));
}

#[test]
fn song_renders_to_an_audible_wav() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let settings = RenderSettings {
        path: dir.path().join("song.wav"),
        options: RenderOptions::new(RATE),
    };
    let report = render_wav(
        &song.project,
        Arc::new(Registry::with_builtins()),
        &settings,
    )
    .expect("render");
    assert!(report.skipped_samples.is_empty());
    assert!(report.seconds >= 4.0, "{report:?}");
    assert!(report.peak > 0.01, "{report:?}");
    let reader = hound::WavReader::open(&settings.path).unwrap();
    assert_eq!(reader.spec().sample_rate, RATE);
}

#[test]
fn headless_session_runs_requests_from_json_lines() {
    let dir = tempfile::tempdir().unwrap();
    let kick = write_wav(dir.path(), "kick.wav", 0.1, 80.0);
    let file = dir.path().join("lines.osp");
    let lines = [
        format!(
            r#"{{"id":1,"payload":{{"hello":{{"protocol_version":{}}}}}}}"#,
            protocol_config::PROTOCOL_VERSION
        ),
        format!(
            r#"{{"id":2,"payload":{{"command":{{"op":"add_sampler_channel","sample":{}}}}}}}"#,
            serde_json::to_string(&kick).unwrap()
        ),
        r#"{"id":3,"payload":{"query":{"query":"info"}}}"#.to_owned(),
        format!(
            r#"{{"id":4,"payload":{{"session":{{"op":"save","path":{}}}}}}}"#,
            serde_json::to_string(&file).unwrap()
        ),
        r#"{"id":5,"payload":{"live":{"op":"play"}}}"#.to_owned(),
    ];
    let mut session = Session::new(Arc::new(Registry::with_builtins()));
    let replies: Vec<ResponseEnvelope> = lines
        .iter()
        .map(|line| {
            let request = decode_request(line).expect(line);
            let reply = ResponseEnvelope::new(request.id, session.handle(request.payload));
            decode_response(&encode_line(&reply).unwrap()).unwrap()
        })
        .collect();
    assert!(
        matches!(&replies[1].result, Outcome::Ok(r) if matches!(**r, Response::ChannelAdded { .. }))
    );
    assert!(
        matches!(&replies[2].result, Outcome::Ok(r) if matches!(&**r, Response::Info(info) if info.channels == 5))
    );
    assert!(file.is_file());
    assert!(matches!(&replies[4].result, Outcome::Error(e) if e.code == ErrorCode::LiveOnly));
}

fn read_float(path: &Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).unwrap();
    assert_eq!(reader.spec().sample_format, hound::SampleFormat::Float);
    reader.samples::<f32>().collect::<Result<_, _>>().unwrap()
}

#[test]
fn stems_sum_to_the_master_render() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let out = dir.path().join("stems");
    std::fs::create_dir(&out).unwrap();
    let settings = StemSettings {
        dir: out.clone(),
        name: "Song".into(),
        options: RenderOptions {
            bit_depth: BitDepthSpec::Float32,
            ..RenderOptions::new(RATE)
        },
    };
    let report = render_stems(
        &song.project,
        Arc::new(Registry::with_builtins()),
        &settings,
    )
    .expect("stems");
    let tracks: Vec<u16> = report.stems.iter().map(|stem| stem.track.0).collect();
    assert_eq!(tracks, [0, 1, 2, 3]);
    assert_eq!(report.stems[0].path, out.join("Song - Master.wav"));
    assert_eq!(report.stems[1].path, out.join("Song - 01 Insert 1.wav"));
    let master = read_float(&report.stems[0].path);
    let mut sum = vec![0.0_f32; master.len()];
    for stem in &report.stems[1..] {
        assert!(stem.peak > 0.0, "{} is silent", stem.name);
        let samples = read_float(&stem.path);
        assert_eq!(samples.len(), master.len(), "{}", stem.name);
        for (total, sample) in sum.iter_mut().zip(samples) {
            *total += sample;
        }
    }
    let worst = master
        .iter()
        .zip(&sum)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(worst < 1e-3, "stems differ from the master by {worst}");
}

#[test]
fn render_formats_come_from_the_extension() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let registry = Arc::new(Registry::with_builtins());
    let wav = render_wav(
        &song.project,
        Arc::clone(&registry),
        &RenderSettings {
            path: dir.path().join("song.wav"),
            options: RenderOptions::new(RATE),
        },
    )
    .unwrap();
    for name in ["song.flac", "song.mp3", "song.ogg"] {
        let spec = RenderSpec {
            path: dir.path().join(name),
            sample_rate: None,
            format: None,
            bit_depth: None,
            tail: None,
            range: None,
            mp3_kbps: None,
            ogg_quality: None,
            dither: None,
            level: None,
            pattern: None,
        };
        let settings = spec.settings(RATE).unwrap();
        let report = render_wav(&song.project, Arc::clone(&registry), &settings).expect(name);
        assert_eq!(report.frames, wav.frames, "{name}");
        let decoded = studio_media::decode_file(&settings.path, RATE).expect(name);
        assert!(
            decoded.frames.abs_diff(wav.frames as usize) <= 3 * 1_152,
            "{name}: {} vs {}",
            decoded.frames,
            wav.frames
        );
    }
    let unknown = RenderSpec {
        path: dir.path().join("song.aiff"),
        sample_rate: None,
        format: None,
        bit_depth: None,
        tail: None,
        range: None,
        mp3_kbps: None,
        ogg_quality: None,
        dither: None,
        level: None,
        pattern: None,
    };
    assert!(matches!(
        unknown.settings(RATE),
        Err(Invalid::UnknownFormat(_))
    ));
    let float_flac = RenderSettings {
        path: dir.path().join("float.flac"),
        options: RenderOptions {
            format: AudioFormatSpec::Flac,
            bit_depth: BitDepthSpec::Float32,
            ..RenderOptions::new(RATE)
        },
    };
    assert!(matches!(
        render_wav(&song.project, Arc::clone(&registry), &float_flac),
        Err(ControlError::Invalid(Invalid::FloatDepth(_)))
    ));
    // Built-in filters panic far below audio rates, so a tiny rate is refused.
    let one_hertz = RenderSettings {
        path: dir.path().join("one-hertz.wav"),
        options: RenderOptions::new(1),
    };
    assert!(matches!(
        render_wav(&song.project, registry, &one_hertz),
        Err(ControlError::Invalid(Invalid::SampleRate(_)))
    ));
}

#[test]
fn a_loop_region_render_covers_only_the_region() {
    let dir = tempfile::tempdir().unwrap();
    let mut song = build(dir.path());
    let registry = Arc::new(Registry::with_builtins());
    let settings = RenderSettings {
        path: dir.path().join("region.wav"),
        options: RenderOptions {
            tail: TailSpec::Cut,
            range: RangeSpec::LoopRegion,
            ..RenderOptions::new(RATE)
        },
    };
    assert!(matches!(
        render_wav(&song.project, Arc::clone(&registry), &settings),
        Err(ControlError::Invalid(Invalid::NoLoopRegion))
    ));
    run(
        &mut song.project,
        Command::SetLoopRegion {
            start: Tick(BAR / 2),
            end: Tick(BAR),
        },
    );
    let report = render_wav(&song.project, registry, &settings).unwrap();
    // Half a bar at 120 bpm is one second.
    assert!(report.frames.abs_diff(u64::from(RATE)) <= 1, "{report:?}");
    assert!(report.peak > 0.0);
}

#[test]
fn consolidate_replaces_clips_with_audio_in_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let file = dir.path().join("song.osp");
    save_project(&song.project, &file).unwrap();
    let mut session = Session::new(Arc::new(Registry::with_builtins()));
    session
        .handle(RequestPayload::Session(SessionCommand::Open { path: file }))
        .unwrap();
    let before = snapshot(&song.project);
    let patterns: Vec<_> = before
        .clips
        .iter()
        .filter(|clip| matches!(clip.source, ClipSourceView::Pattern { .. }))
        .collect();
    assert_eq!(patterns.len(), 2);
    let ids: Vec<_> = patterns.iter().map(|clip| clip.id).collect();
    let Response::Consolidated {
        path,
        clip,
        track,
        start,
        length,
        replaced,
        ..
    } = session
        .handle(RequestPayload::Session(SessionCommand::Consolidate(
            ConsolidateSpec {
                clips: ids.clone(),
                dir: None,
                sample_rate: None,
                tail: None,
            },
        )))
        .expect("consolidate")
    else {
        panic!("not consolidated");
    };
    assert_eq!(path, dir.path().join("Rendered").join("Consolidated 1.wav"));
    assert!(path.is_file());
    assert_eq!(start, Tick::ZERO);
    assert_eq!(track, patterns[0].track);
    assert_eq!(replaced, ids);
    // Two bars plus the one second tail, at 120 bpm.
    assert_eq!(length, Tick(2 * BAR + 2 * 96));
    let Response::Snapshot(after) = session
        .handle(RequestPayload::Query(Query::Snapshot))
        .unwrap()
    else {
        panic!("snapshot");
    };
    let placed = after.clips.iter().find(|c| c.id == clip).expect("new clip");
    assert_eq!((placed.start, placed.track), (Tick::ZERO, track));
    assert!(after.clips.iter().all(|c| !ids.contains(&c.id)));

    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    let Response::Snapshot(undone) = session
        .handle(RequestPayload::Query(Query::Snapshot))
        .unwrap()
    else {
        panic!("snapshot");
    };
    assert_eq!(undone.clips, before.clips);
    assert_eq!(undone.channels, before.channels);
}

/// Renders `project` as 32-bit float with the tail cut and returns the
/// left channel.
fn render_left(project: &Project, path: PathBuf, range: RangeSpec) -> Vec<f32> {
    let settings = RenderSettings {
        path: path.clone(),
        options: RenderOptions {
            bit_depth: BitDepthSpec::Float32,
            tail: TailSpec::Cut,
            range,
            ..RenderOptions::new(RATE)
        },
    };
    render_wav(project, Arc::new(Registry::with_builtins()), &settings).expect("render");
    read_float(&path).into_iter().step_by(2).collect()
}

/// A one second mono float WAV whose samples rise from 0 to 0.5.
fn write_ramp(dir: &Path) -> PathBuf {
    let path = dir.join("ramp.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..RATE {
        writer
            .write_sample(0.5 * frame as f32 / RATE as f32)
            .unwrap();
    }
    writer.finalize().unwrap();
    path
}

/// A project at 120 bpm with `wav` placed at the start of the first track.
fn one_audio_clip(wav: &Path) -> (Project, studio_core::ClipId) {
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: 120.0 });
    let track = project.playlist.tracks[0].id;
    let Response::AudioClipPlaced { clip, length, .. } = run(
        &mut project,
        Command::PlaceAudioClip {
            track,
            sample: wav.to_path_buf(),
            start: Tick::ZERO,
            length: None,
            mixer_track: None,
        },
    ) else {
        panic!("audio clip");
    };
    // One second at 120 bpm is two beats.
    assert_eq!(length, Tick(2 * 96));
    (project, clip)
}

fn stretch(project: &mut Project, clip: studio_core::ClipId, semitones: i16, reverse: bool) {
    run(
        project,
        Command::SetAudioClipStretch {
            clip,
            stretch: None,
            semitones: Some(semitones),
            cents: None,
            resize: None,
            reverse: Some(reverse),
            varispeed: Some(semitones != 0),
            stretch_mode: None,
            source_bpm: None,
            follow_tempo: None,
        },
    );
}

#[test]
fn a_reversed_clip_renders_its_sample_backwards() {
    let dir = tempfile::tempdir().unwrap();
    let (mut project, clip) = one_audio_clip(&write_ramp(dir.path()));
    let forward = render_left(&project, dir.path().join("forward.wav"), RangeSpec::Song);
    stretch(&mut project, clip, 0, true);
    let backward = render_left(&project, dir.path().join("backward.wav"), RangeSpec::Song);
    let frames = RATE as usize;
    assert!(forward.len() >= frames && backward.len() >= frames);
    assert!(forward[frames - 10] > forward[10], "the ramp rises");
    // Leave the clip edges out, where a declick may shape the level.
    for frame in (frames / 100..frames - frames / 100).step_by(97) {
        let mirrored = forward[frames - 1 - frame];
        assert!(
            (backward[frame] - mirrored).abs() < 1e-4,
            "frame {frame}: {} vs {mirrored}",
            backward[frame]
        );
    }
}

/// Upward zero crossings per second over `samples`.
fn crossing_rate(samples: &[f32]) -> f64 {
    let ups = samples
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count();
    ups as f64 * f64::from(RATE) / samples.len() as f64
}

#[test]
fn varispeed_up_an_octave_halves_the_length_and_doubles_the_pitch() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "tone.wav", 1.0, 440.0);
    let (mut project, clip) = one_audio_clip(&wav);
    stretch(&mut project, clip, 12, false);
    let placed = *project.clip(clip).unwrap();
    assert_eq!(placed.length, Tick(96), "half the length");
    let range = RangeSpec::Ticks {
        start: Tick::ZERO,
        end: Tick(2 * 96),
    };
    let left = render_left(&project, dir.path().join("tape.wav"), range);
    let half = RATE as usize / 2;
    let heard = &left[half / 10..half - half / 10];
    let rate = crossing_rate(heard);
    assert!((rate - 880.0).abs() < 5.0, "an octave up: {rate} Hz");
    let after = &left[half + half / 10..];
    let loudest = after.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!(loudest < 1e-4, "silent after half a second: {loudest}");
}

/// Frames up to the last one louder than -60 dBFS.
fn audible_frames(samples: &[f32]) -> usize {
    samples
        .iter()
        .rposition(|sample| sample.abs() > 1e-3)
        .map_or(0, |last| last + 1)
}

/// Sets `stretch`, `semitones` and `mode` on `clip`, keeping the pitch
/// independent of the length.
fn restretch(
    project: &mut Project,
    clip: studio_core::ClipId,
    stretch: ClipStretchSpec,
    semitones: i16,
    mode: StretchModeSpec,
) {
    run(
        project,
        Command::SetAudioClipStretch {
            clip,
            stretch: Some(stretch),
            semitones: Some(semitones),
            cents: Some(0),
            resize: None,
            reverse: None,
            varispeed: Some(false),
            stretch_mode: Some(mode),
            source_bpm: None,
            follow_tempo: None,
        },
    );
}

/// Renders the first `seconds` of `project` with every clip audible.
fn render_seconds(project: &Project, path: PathBuf, seconds: u64) -> Vec<f32> {
    // 120 bpm: two beats a second.
    let range = RangeSpec::Ticks {
        start: Tick::ZERO,
        end: Tick(seconds * 2 * 96),
    };
    render_left(project, path, range)
}

#[test]
fn a_pitch_shift_keeps_the_length_and_moves_f0_by_the_interval() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "tone.wav", 1.0, 440.0);
    let (mut project, clip) = one_audio_clip(&wav);
    restretch(
        &mut project,
        clip,
        ClipStretchSpec::Off,
        7,
        StretchModeSpec::KeepPitch,
    );
    assert_eq!(
        project.clip(clip).unwrap().length,
        Tick(2 * 96),
        "same length"
    );
    let left = render_seconds(&project, dir.path().join("fifth.wav"), 2);
    let frames = RATE as usize;
    let length = audible_frames(&left) as f64 / frames as f64;
    assert!((length - 1.0).abs() < 0.01, "length {length} s");
    let rate = crossing_rate(&left[frames / 10..frames - frames / 10]);
    let expected = 440.0 * 2.0_f64.powf(7.0 / 12.0);
    assert!(
        (rate / expected - 1.0).abs() < 0.01,
        "a fifth up: {rate} Hz, want {expected}"
    );
}

#[test]
fn a_time_stretch_hits_the_target_length_and_keeps_the_pitch() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "tone.wav", 1.0, 440.0);
    let (mut project, clip) = one_audio_clip(&wav);
    restretch(
        &mut project,
        clip,
        ClipStretchSpec::Ratio { ratio: 1.5 },
        0,
        StretchModeSpec::KeepPitch,
    );
    assert_eq!(project.clip(clip).unwrap().length, Tick(3 * 96));
    let left = render_seconds(&project, dir.path().join("long.wav"), 3);
    let length = audible_frames(&left) as f64 / f64::from(RATE);
    assert!((length / 1.5 - 1.0).abs() < 0.01, "length {length} s");
    let rate = crossing_rate(&left[RATE as usize / 10..RATE as usize * 14 / 10]);
    assert!((rate / 440.0 - 1.0).abs() < 0.01, "pitch kept: {rate} Hz");
}

#[test]
fn a_resampled_stretch_plays_slower_and_lower() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "tone.wav", 1.0, 440.0);
    let (mut project, clip) = one_audio_clip(&wav);
    restretch(
        &mut project,
        clip,
        ClipStretchSpec::Ratio { ratio: 2.0 },
        0,
        StretchModeSpec::Resample,
    );
    assert_eq!(project.clip(clip).unwrap().length, Tick(4 * 96));
    let left = render_seconds(&project, dir.path().join("tape.wav"), 3);
    let length = audible_frames(&left) as f64 / f64::from(RATE);
    assert!((length / 2.0 - 1.0).abs() < 0.01, "length {length} s");
    let rate = crossing_rate(&left[RATE as usize / 10..RATE as usize * 19 / 10]);
    assert!(
        (rate / 220.0 - 1.0).abs() < 0.01,
        "an octave down: {rate} Hz"
    );
}

#[test]
fn clip_gain_scales_the_render_and_a_muted_clip_is_silent() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "tone.wav", 1.0, 440.0);
    let (mut project, clip) = one_audio_clip(&wav);
    let peak = |samples: &[f32]| samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    let full = peak(&render_seconds(&project, dir.path().join("full.wav"), 1));
    run(
        &mut project,
        Command::SetAudioClipGain {
            clip,
            gain_db: -6.02,
        },
    );
    let quiet = peak(&render_seconds(&project, dir.path().join("quiet.wav"), 1));
    assert!((quiet / full - 0.5).abs() < 0.01, "{quiet} vs {full}");
    assert!(
        apply(
            &mut project,
            Command::SetAudioClipGain {
                clip,
                gain_db: 30.0,
            },
        )
        .is_err(),
        "over +24 dB"
    );
    run(
        &mut project,
        Command::SetClipsMuted {
            clips: vec![clip],
            muted: true,
        },
    );
    assert!(project.clip(clip).unwrap().muted);
    let muted = peak(&render_seconds(&project, dir.path().join("muted.wav"), 1));
    assert_eq!(muted, 0.0);
}

#[test]
fn a_bounced_pattern_nulls_against_the_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let kick_wav = write_wav(dir.path(), "kick.wav", 0.2, 60.0);
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: 120.0 });
    run(
        &mut project,
        Command::SetMpe {
            mode: Some(MpeModeSpec::Lower),
            members: Some(5),
            bend_range: None,
        },
    );
    let (kick, lead) = channels(&mut project, &kick_wav);
    let pattern = patterns(&mut project, kick, lead);
    let tracks: Vec<PlaylistTrackId> = project.playlist.tracks.iter().map(|t| t.id).collect();
    run(
        &mut project,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track: tracks[0],
                pattern,
                start: Tick::ZERO,
                length: None,
            }],
        },
    );
    let range = RangeSpec::Ticks {
        start: Tick::ZERO,
        end: Tick(2 * BAR),
    };
    let original = render_left(&project, dir.path().join("pattern.wav"), range);

    let file = dir.path().join("song.osp");
    save_project(&project, &file).unwrap();
    let mut session = Session::new(Arc::new(Registry::with_builtins()));
    session
        .handle(RequestPayload::Session(SessionCommand::Open { path: file }))
        .unwrap();
    let Response::Consolidated {
        path,
        track,
        start,
        replaced,
        ..
    } = session
        .handle(RequestPayload::Session(SessionCommand::BouncePattern(
            BouncePatternSpec {
                pattern,
                track: tracks[1],
                start: Tick::ZERO,
                dir: None,
                sample_rate: None,
                tail: None,
            },
        )))
        .expect("bounce")
    else {
        panic!("not bounced");
    };
    assert!(path.is_file());
    assert_eq!((track, start), (tracks[1], Tick::ZERO));
    assert!(replaced.is_empty(), "the pattern clip stays");
    session
        .handle(RequestPayload::Command(Command::SetPlaylistTrack {
            track: tracks[0],
            setting: PlaylistTrackSetting::Muted(true),
        }))
        .unwrap();
    let audio = render_left(session.project(), dir.path().join("bounced.wav"), range);
    let peak = original.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
    assert!(peak > 0.01, "the pattern is audible: {peak}");
    let residue = original
        .iter()
        .zip(&audio)
        .fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()));
    assert!(residue < peak * 1e-3, "residue {residue} of peak {peak}");
}

/// Renders the test song with `options` to `name` and returns the report.
fn render_as(dir: &Path, song: &Song, name: &str, options: RenderOptions) -> RenderReport {
    let settings = RenderSettings {
        path: dir.join(name),
        options,
    };
    render_wav(
        &song.project,
        Arc::new(Registry::with_builtins()),
        &settings,
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// A decoded file, interleaved.
fn decoded(path: &Path) -> Vec<f32> {
    let buffer = studio_media::decode_file(path, RATE).unwrap();
    assert_eq!(buffer.channels, 2);
    let (left, right) = buffer.data.split_at(buffer.frames);
    left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect()
}

fn loudness_of(samples: &[f32]) -> f32 {
    studio_engine::measure_loudness(samples, 2, RATE)
        .integrated_lufs
        .unwrap()
}

#[test]
fn every_format_decodes_back_to_the_render() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let base = RenderOptions {
        tail: TailSpec::Cut,
        ..RenderOptions::new(RATE)
    };
    let reference = {
        let options = RenderOptions {
            bit_depth: BitDepthSpec::Float32,
            ..base.clone()
        };
        let report = render_as(dir.path(), &song, "reference.wav", options);
        read_float(&report.path)
    };
    let lossless = [
        (
            "pcm16.wav",
            AudioFormatSpec::Wav,
            BitDepthSpec::Pcm16,
            32_767.0,
        ),
        (
            "pcm24.wav",
            AudioFormatSpec::Wav,
            BitDepthSpec::Pcm24,
            8_388_607.0,
        ),
        (
            "pcm16.flac",
            AudioFormatSpec::Flac,
            BitDepthSpec::Pcm16,
            32_767.0,
        ),
        (
            "pcm24.flac",
            AudioFormatSpec::Flac,
            BitDepthSpec::Pcm24,
            8_388_607.0,
        ),
    ];
    for (name, format, bit_depth, scale) in lossless {
        let options = RenderOptions {
            format,
            bit_depth,
            ..base.clone()
        };
        render_as(dir.path(), &song, name, options);
        let samples = decoded(&dir.path().join(name));
        assert_eq!(samples.len(), reference.len(), "{name}");
        // Rounding is half a step and the dither at most one more; the
        // decoder divides by 2^(bits-1), one step more at full scale.
        // Integer files clip at full scale.
        let worst = samples
            .iter()
            .zip(&reference)
            .map(|(a, b)| (a - b.clamp(-1.0, 1.0)).abs() * scale)
            .fold(0.0_f32, f32::max);
        assert!(worst <= 2.6, "{name}: {worst} steps off");
    }
    let wanted = loudness_of(&reference);
    for (name, format) in [
        ("song.mp3", AudioFormatSpec::Mp3),
        ("song.ogg", AudioFormatSpec::Ogg),
    ] {
        let options = RenderOptions {
            format,
            ..base.clone()
        };
        render_as(dir.path(), &song, name, options);
        let samples = decoded(&dir.path().join(name));
        // Encoder delay and padding add a few frames at most.
        assert!(
            samples.len().abs_diff(reference.len()) <= 2 * 3 * 1_152,
            "{name}"
        );
        let lufs = loudness_of(&samples);
        assert!((lufs - wanted).abs() < 0.5, "{name}: {lufs} vs {wanted}");
    }
}

#[test]
fn a_loudness_target_is_reported_and_measured_in_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let options = RenderOptions {
        bit_depth: BitDepthSpec::Float32,
        level: LevelMode::Loudness {
            lufs: -16.0,
            true_peak_db: -1.0,
        },
        ..RenderOptions::new(RATE)
    };
    let report = render_as(dir.path(), &song, "loud.wav", options);
    let lufs = report.loudness.integrated_lufs.unwrap();
    let true_peak = report.loudness.true_peak_dbtp.unwrap();
    assert!(true_peak <= -1.0 + 1e-3, "{true_peak}");
    assert!(
        (lufs - -16.0).abs() < 0.01 || (true_peak - -1.0).abs() < 0.01,
        "{:?}",
        report.loudness
    );
    let file = loudness_of(&read_float(&report.path));
    assert!((file - lufs).abs() < 0.01, "{file} vs {lufs}");

    let normalized = RenderOptions {
        bit_depth: BitDepthSpec::Float32,
        level: LevelMode::Normalize { ceiling_db: 0.0 },
        ..RenderOptions::new(RATE)
    };
    let report = render_as(dir.path(), &song, "normal.wav", normalized);
    assert!((report.peak - 1.0).abs() < 1e-4, "{}", report.peak);

    let bad = RenderOptions {
        level: LevelMode::Loudness {
            lufs: 3.0,
            true_peak_db: -1.0,
        },
        ..RenderOptions::new(RATE)
    };
    let settings = RenderSettings {
        path: dir.path().join("bad.wav"),
        options: bad,
    };
    let error = render_wav(
        &song.project,
        Arc::new(Registry::with_builtins()),
        &settings,
    )
    .expect_err("too loud");
    assert!(matches!(
        error,
        ControlError::Invalid(Invalid::Level { name: "lufs", .. })
    ));
}

#[test]
fn normalized_stems_keep_the_master_gain_and_still_sum() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let out = dir.path().join("stems");
    std::fs::create_dir(&out).unwrap();
    let settings = StemSettings {
        dir: out,
        name: "Song".into(),
        options: RenderOptions {
            bit_depth: BitDepthSpec::Float32,
            level: LevelMode::Normalize { ceiling_db: -1.0 },
            ..RenderOptions::new(RATE)
        },
    };
    let report = render_stems(
        &song.project,
        Arc::new(Registry::with_builtins()),
        &settings,
    )
    .expect("stems");
    // One file per active insert, plus the master.
    assert_eq!(report.stems.len(), stem_tracks(&song.project).len() + 1);
    let gain = report.stems[0].loudness.gain_db;
    assert!(gain != 0.0);
    assert!(
        report
            .stems
            .iter()
            .all(|stem| stem.loudness.gain_db == gain)
    );
    let master = read_float(&report.stems[0].path);
    let mut sum = vec![0.0_f32; master.len()];
    for stem in &report.stems[1..] {
        for (total, sample) in sum.iter_mut().zip(read_float(&stem.path)) {
            *total += sample;
        }
    }
    let worst = master
        .iter()
        .zip(&sum)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(worst < 1e-3, "stems differ from the master by {worst}");
}

#[test]
fn pattern_mode_renders_only_the_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let song = build(dir.path());
    let options = RenderOptions {
        bit_depth: BitDepthSpec::Float32,
        tail: TailSpec::Cut,
        pattern: Some(song.drums),
        ..RenderOptions::new(RATE)
    };
    let report = render_as(dir.path(), &song, "drums.wav", options);
    // One bar of 16 steps at 120 bpm is two seconds.
    assert!((report.seconds - 2.0).abs() < 0.01, "{}", report.seconds);
    assert!(report.peak > 0.01);
    let missing = RenderOptions {
        pattern: Some(PatternId(9_999)),
        ..RenderOptions::new(RATE)
    };
    let settings = RenderSettings {
        path: dir.path().join("none.wav"),
        options: missing,
    };
    assert!(
        render_wav(
            &song.project,
            Arc::new(Registry::with_builtins()),
            &settings
        )
        .is_err()
    );
}

/// A plugin whose helper process ends while it loads.
struct Failing(studio_plugin::ProcessorInfo);

impl studio_plugin::ProcessorFactory for Failing {
    fn info(&self) -> &studio_plugin::ProcessorInfo {
        &self.0
    }

    fn create(
        &self,
        _: &studio_plugin::ProcessorState,
    ) -> Result<studio_plugin::ProcessorInstance, studio_plugin::PluginError> {
        Err(studio_plugin::PluginError::CreateFailed {
            id: self.0.id.clone(),
            reason: "killed by signal 11".into(),
        })
    }

    fn can_sandbox(&self) -> bool {
        true
    }
}

#[test]
fn a_render_with_a_crashed_sandboxed_plugin_fails_and_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut song = build(dir.path());
    let id = studio_plugin::ProcessorId::new("clap:test.failing");
    let mut registry = Registry::with_builtins();
    let info = studio_plugin::ProcessorInfo {
        id: id.clone(),
        name: "Failing".into(),
        vendor: String::new(),
        kind: studio_plugin::ProcessorKind::Effect,
    };
    assert!(registry.register(Arc::new(Failing(info))).is_ok());
    let slot = song.project.allocate_effect_slot_id();
    song.project.mixer.tracks[0]
        .effects
        .push(studio_core::EffectSlot::new(
            slot,
            studio_plugin::ProcessorConfig {
                sandbox: Some(true),
                ..studio_plugin::ProcessorConfig::new(id)
            },
        ));
    let settings = RenderSettings {
        path: dir.path().join("crashed.wav"),
        options: RenderOptions::new(RATE),
    };
    let error = render_wav(&song.project, Arc::new(registry), &settings).unwrap_err();
    assert!(
        matches!(error, ControlError::PluginCrashed { .. }),
        "{error}"
    );
    assert!(error.to_string().contains("killed by signal 11"), "{error}");
    assert!(!settings.path.exists());
}
