//! The exported file matches what the renderer produces.

#[path = "support/song.rs"]
mod support;

use studio_core::Tick;
use studio_core::time::frames_per_tick;
use studio_core::{EngineCommand, EngineControl, PlayMode};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{
    BitDepth, ExportOptions, LevelMode, RenderRange, Renderer, TailMode, export_wav, render_offline,
};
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
        let report = export_wav(
            &song,
            Vec::new(),
            RATE,
            &ExportOptions {
                bit_depth,
                ..ExportOptions::default()
            },
            &path,
        )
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

    // The tempo change lands on its own frame, 400, so the body is exactly
    // one tick at 75 BPM and the rest at 150.
    assert_eq!(report.frames, 19_400 + u64::from(RATE));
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
            ..Default::default()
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
            ..Default::default()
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

#[allow(clippy::expect_used, reason = "test helper")]
fn read_float(path: &std::path::Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).expect("open");
    assert_eq!(reader.spec().sample_format, hound::SampleFormat::Float);
    assert_eq!(reader.spec().bits_per_sample, 32);
    reader.samples().collect::<Result<_, _>>().expect("samples")
}

#[allow(clippy::expect_used, reason = "test helper")]
fn float_export(tail: TailMode, range: Option<RenderRange>) -> (u64, Vec<f32>) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("song.wav");
    let options = ExportOptions {
        bit_depth: BitDepth::Float32,
        tail,
        range,
        ..ExportOptions::default()
    };
    let report = export_wav(&song(8, 3), Vec::new(), RATE, &options, &path).expect("export");
    (report.frames, read_float(&path))
}

#[test]
fn float_export_writes_the_renderer_output_unchanged() {
    let song = song(8, 3);
    let (mut renderer, mut handle) = Renderer::new(RATE, MAX_BLOCK_FRAMES);
    for command in [
        EngineCommand::SwapSong(Box::new(song.clone())),
        EngineCommand::SetPlayMode(PlayMode::Song),
        EngineCommand::Play,
    ] {
        handle.send(command).expect("queue");
    }
    let (frames, written) = float_export(TailMode::Leave, None);
    let mut expected = vec![0.0_f32; frames as usize * 2];
    for block in expected.chunks_mut(CHECK_FRAMES * 2) {
        renderer.render(block);
        handle.collect_garbage();
    }
    assert!(written == expected, "float samples differ");
}

#[test]
fn tail_modes_set_the_file_length() {
    let song = song(8, 3);
    let body = (song.song_length.0 as f64 * frames_per_tick(RATE, song.tempo)).ceil() as u64;
    let (leave_frames, leave) = float_export(TailMode::Leave, None);
    let (cut_frames, cut) = float_export(TailMode::Cut, None);
    let (wrap_frames, wrap) = float_export(TailMode::Wrap, None);
    assert_eq!(leave_frames, body + u64::from(RATE));
    assert_eq!(cut_frames, body);
    assert_eq!(wrap_frames, body);
    assert_eq!(cut.len() as u64, body * 2);
    // Cut is the leave render without its tail.
    assert!(cut[..] == leave[..cut.len()]);
    // Wrap adds the tail onto the start.
    let body = body as usize * 2;
    let tail = &leave[body..];
    assert!(tail.iter().any(|sample| *sample != 0.0), "no tail to wrap");
    for (index, sample) in wrap.iter().enumerate() {
        let added = tail.get(index).copied().unwrap_or(0.0);
        assert_eq!(*sample, leave[index] + added, "frame {}", index / 2);
    }
}

#[test]
fn a_range_renders_only_that_stretch() {
    let song = song(8, 3);
    let bar = u64::from(studio_core::PPQ) * 4;
    let range = RenderRange {
        start: Tick(bar),
        end: Tick(bar * 2),
    };
    let (frames, written) = float_export(TailMode::Cut, Some(range));
    let expected = (bar as f64 * frames_per_tick(RATE, song.tempo)).ceil() as u64;
    assert!(frames.abs_diff(expected) <= 1, "{frames} vs {expected}");
    assert_eq!(written.len() as u64, frames * 2);
    // The range starts in the middle of the song, where clips are playing.
    assert!(written[..2_000].iter().any(|sample| *sample != 0.0));
}

#[test]
fn an_export_ignores_performance_mode() {
    let mut song = song(4, 1);
    let dir = tempfile::tempdir().unwrap();
    let options = ExportOptions::default();
    let write = |song: &studio_core::RenderSong, name: &str| {
        let path = dir.path().join(name);
        export_wav(song, Vec::new(), RATE, &options, &path).unwrap();
        std::fs::read(path).unwrap()
    };
    let arrangement = write(&song, "off.wav");
    song.performance.enabled = true;
    assert_eq!(write(&song, "on.wav"), arrangement);
}

#[allow(clippy::expect_used, reason = "test helper")]
fn int_samples(path: &std::path::Path) -> Vec<i32> {
    let mut reader = hound::WavReader::open(path).expect("open");
    reader.samples().collect::<Result<_, _>>().expect("samples")
}

#[test]
fn dither_changes_integer_files_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let export = |name: &str, bit_depth: BitDepth, dither: bool| {
        let path = dir.path().join(name);
        let options = ExportOptions {
            bit_depth,
            tail: TailMode::Cut,
            dither,
            ..ExportOptions::default()
        };
        export_wav(&song(8, 3), Vec::new(), RATE, &options, &path).expect("export");
        path
    };
    // 32-bit float is not a reduction, so dither leaves it bit for bit.
    let plain = read_float(&export("plain.wav", BitDepth::Float32, false));
    let dithered = read_float(&export("dithered.wav", BitDepth::Float32, true));
    assert!(plain == dithered, "float output was dithered");
    for depth in [BitDepth::Sixteen, BitDepth::TwentyFour] {
        let plain = int_samples(&export("plain.wav", depth, false));
        let dithered = int_samples(&export("dithered.wav", depth, true));
        assert_eq!(plain.len(), dithered.len());
        let changed = plain.iter().zip(&dithered).filter(|(a, b)| a != b).count();
        assert!(changed > plain.len() / 4, "{depth:?}: {changed} changed");
        // TPDF of one LSB peak rounds to at most one step away.
        assert!(
            plain
                .iter()
                .zip(&dithered)
                .all(|(a, b)| a.abs_diff(*b) <= 1)
        );
    }
}

#[test]
fn normalize_puts_the_peak_at_the_ceiling() {
    let options = ExportOptions {
        tail: TailMode::Cut,
        level: LevelMode::Normalize { ceiling_db: -1.0 },
        ..ExportOptions::default()
    };
    let audio = render_offline(&song(8, 3), Vec::new(), RATE, &options, |_| {
        std::ops::ControlFlow::Continue(())
    })
    .expect("render")
    .expect("finished");
    let peak = audio.samples.iter().fold(0.0_f32, |p, s| p.max(s.abs()));
    assert!((20.0 * peak.log10() - -1.0).abs() < 1e-3, "{peak}");
    assert!((audio.peak - peak).abs() < 1e-6);
    assert!(audio.gain_db != 0.0);
}

#[test]
fn a_loudness_target_lands_on_the_report_and_the_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("loud.wav");
    let options = ExportOptions {
        bit_depth: BitDepth::Float32,
        tail: TailMode::Cut,
        level: LevelMode::Loudness {
            lufs: -18.0,
            true_peak_db: 0.0,
        },
        ..ExportOptions::default()
    };
    let report = export_wav(&song(8, 3), Vec::new(), RATE, &options, &path).expect("export");
    let lufs = report.loudness.integrated_lufs.expect("loud enough");
    let true_peak = report.loudness.true_peak_dbtp.expect("not silent");
    assert!(true_peak <= 1e-3, "{true_peak}");
    // Either the target was reached or the ceiling stopped the gain.
    assert!(
        (lufs - -18.0).abs() < 0.01 || true_peak.abs() < 0.01,
        "{lufs} {true_peak}"
    );
    let measured = studio_engine::measure_loudness(&read_float(&path), 2, RATE);
    let file = measured.integrated_lufs.expect("loud enough");
    assert!((file - lufs).abs() < 0.01, "{file} vs {lufs}");
}
