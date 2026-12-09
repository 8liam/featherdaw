//! The exported file matches what the renderer produces.

#[path = "support/song.rs"]
mod support;

use studio_core::time::frames_per_tick;
use studio_core::{EngineCommand, EngineControl, PlayMode};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{BitDepth, ExportOptions, Renderer, export_wav};
use support::song;

const RATE: u32 = 48_000;
/// A block size unlike the exporter's, to show the output does not depend on it.
const CHECK_FRAMES: usize = 191;

#[test]
fn export_matches_the_renderer_sample_for_sample() {
    let song = song(8, 3);
    let body = (song.song_length.0 as f64 * frames_per_tick(RATE, song.tempo)).ceil() as usize;
    let frames = body + RATE as usize;

    let (mut renderer, mut handle) = Renderer::new(RATE, MAX_BLOCK_FRAMES);
    for command in [
        EngineCommand::SwapSong(Box::new(song.clone())),
        EngineCommand::SetPlayMode(PlayMode::Song),
        EngineCommand::Play,
    ] {
        handle.send(command).expect("queue");
    }
    let mut expected = vec![0.0_f32; frames * 2];
    for block in expected.chunks_mut(CHECK_FRAMES * 2) {
        renderer.render(block);
        handle.collect_garbage();
    }

    let dir = tempfile::tempdir().expect("temp dir");
    for (bit_depth, full_scale) in [
        (BitDepth::Sixteen, f32::from(i16::MAX)),
        (BitDepth::TwentyFour, 8_388_607.0),
    ] {
        let path = dir.path().join("song.wav");
        let report = export_wav(&song, Vec::new(), RATE, &ExportOptions { bit_depth }, &path)
            .expect("export");
        let mut reader = hound::WavReader::open(&path).expect("open");
        assert_eq!(reader.spec().sample_rate, RATE);
        assert_eq!(reader.spec().channels, 2);
        assert_eq!(report.frames, frames as u64);
        assert_eq!(reader.duration() as usize, frames);
        let written: Vec<i32> = reader.samples().collect::<Result<_, _>>().expect("samples");
        let wanted: Vec<i32> = expected
            .iter()
            .map(|sample| (sample.clamp(-1.0, 1.0) * full_scale).round() as i32)
            .collect();
        assert!(written == wanted, "{bit_depth:?} differs");
        assert!(report.peak > 0.0);
        // The tail ends in silence.
        assert!(written[written.len() - 2_000..].iter().all(|s| *s == 0));
    }
}

#[test]
fn tempo_automated_export_writes_the_full_rendered_body_and_tail() {
    use studio_core::{
        AutomationPoint, AutomationScale, Bpm, CurveShape, PPQ, RenderAutomation,
        RenderAutomationSpan, RenderAutomationTarget, RenderSong, Tick,
    };

    let point = |tick, value| AutomationPoint {
        time: Tick(tick),
        value,
        shape: CurveShape::Hold,
        tension: 0.0,
    };
    let song = RenderSong {
        tempo: Bpm(75.0),
        song_length: Tick(u64::from(PPQ)),
        automation: vec![RenderAutomation {
            target: RenderAutomationTarget::Tempo,
            scale: AutomationScale::Linear {
                min: 75.0,
                max: 150.0,
            },
            spans: vec![RenderAutomationSpan {
                start: Tick::ZERO,
                end: Tick(u64::from(PPQ)),
                offset: Tick::ZERO,
                points: [point(0, 0.0), point(1, 1.0)].into(),
            }],
        }],
        ..RenderSong::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tempo.wav");
    let report = export_wav(&song, Vec::new(), RATE, &ExportOptions::default(), &path).unwrap();

    // The tempo change at frame 400 is sampled at frame 448. Those extra
    // 48 frames at half speed add 24 frames to the body.
    assert_eq!(report.frames, 19_424 + u64::from(RATE));
    let reader = hound::WavReader::open(&path).unwrap();
    assert_eq!(u64::from(reader.duration()), report.frames);
}

#[test]
fn cancelling_stops_the_render_and_removes_the_partial_file() {
    use std::ops::ControlFlow;
    use studio_engine::export_wav_with_progress;

    let song = song(8, 3);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("song.wav");
    let mut calls = 0;
    let result = export_wav_with_progress(
        &song,
        Vec::new(),
        RATE,
        &ExportOptions {
            bit_depth: BitDepth::Sixteen,
        },
        &path,
        |_| {
            calls += 1;
            if calls > 3 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        },
    )
    .expect("cancel is not an error");
    assert!(result.is_none());
    assert!(!path.exists(), "partial file left behind");
}

#[test]
fn progress_rises_to_one_and_finishes() {
    use std::ops::ControlFlow;
    use studio_engine::export_wav_with_progress;

    let song = song(8, 3);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("song.wav");
    let mut seen = Vec::new();
    let report = export_wav_with_progress(
        &song,
        Vec::new(),
        RATE,
        &ExportOptions {
            bit_depth: BitDepth::Sixteen,
        },
        &path,
        |fraction| {
            seen.push(fraction);
            ControlFlow::Continue(())
        },
    )
    .expect("export");
    assert!(report.is_some());
    assert!(path.is_file());
    assert!(seen.windows(2).all(|pair| pair[0] <= pair[1] + 1e-4));
    assert!(*seen.last().unwrap() > 0.99);
}
