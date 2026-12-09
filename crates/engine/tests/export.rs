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
