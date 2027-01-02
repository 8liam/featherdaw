use std::path::PathBuf;

use hound::{SampleFormat, WavSpec, WavWriter};

use super::{decode_file, decode_file_with_head};
use crate::encode::{EncodeFormat, FlacBits, encode_file};
use crate::probe::probe_info;

const SOURCE_RATE: u32 = 44_100;
const TARGET_RATE: u32 = 48_000;
const FRAMES: usize = 22_050;

fn write_wav(dir: &tempfile::TempDir, channels: u16, frames: usize) -> PathBuf {
    let path = dir.path().join(format!("tone_{channels}_{frames}.wav"));
    let spec = WavSpec {
        channels,
        sample_rate: SOURCE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    for frame in 0..frames {
        let phase = frame as f32 * 440.0 / SOURCE_RATE as f32 * std::f32::consts::TAU;
        for channel in 0..channels {
            let level = 8_000.0 / f32::from(channel + 1);
            writer.write_sample((phase.sin() * level) as i16).unwrap();
        }
    }
    writer.finalize().unwrap();
    path
}

fn expected_frames(frames: usize) -> f64 {
    frames as f64 * f64::from(TARGET_RATE) / f64::from(SOURCE_RATE)
}

#[test]
fn decodes_and_resamples_mono_and_stereo() {
    let dir = tempfile::tempdir().unwrap();
    for channels in [1_u16, 2] {
        let buffer = decode_file(&write_wav(&dir, channels, FRAMES), TARGET_RATE).unwrap();
        assert_eq!(buffer.sample_rate, TARGET_RATE);
        assert_eq!(buffer.channels, channels);
        assert!((buffer.frames as f64 - expected_frames(FRAMES)).abs() <= 1.0);
        assert_eq!(buffer.data.len(), buffer.frames * usize::from(channels));
        let peak = buffer.data[..buffer.frames]
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        assert!((peak - 8_000.0 / 32_768.0).abs() < 0.01, "peak {peak}");
    }
}

#[test]
fn very_short_files_keep_the_ratio() {
    let dir = tempfile::tempdir().unwrap();
    for frames in [1, 10, 1023, 1025] {
        let buffer = decode_file(&write_wav(&dir, 1, frames), TARGET_RATE).unwrap();
        assert!(
            (buffer.frames as f64 - expected_frames(frames)).abs() <= 1.0,
            "{frames} gave {}",
            buffer.frames
        );
    }
}

#[test]
fn matching_rate_is_not_resampled() {
    let dir = tempfile::tempdir().unwrap();
    let buffer = decode_file(&write_wav(&dir, 2, FRAMES), SOURCE_RATE).unwrap();
    assert_eq!(buffer.frames, FRAMES);
}

#[test]
fn more_than_two_channels_become_stereo() {
    let dir = tempfile::tempdir().unwrap();
    let buffer = decode_file(&write_wav(&dir, 4, 100), SOURCE_RATE).unwrap();
    assert_eq!(buffer.channels, 2);
    assert_eq!(buffer.frames, 100);
}

#[test]
fn probe_reads_the_header() {
    let dir = tempfile::tempdir().unwrap();
    let info = probe_info(&write_wav(&dir, 2, FRAMES)).unwrap();
    assert_eq!(info.channels, 2);
    assert_eq!(info.sample_rate, SOURCE_RATE);
    assert!((info.duration_secs - 0.5).abs() < 1e-6);
    assert_eq!(info.format, "wave");
}

#[test]
fn missing_and_garbage_files_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    assert!(decode_file(&dir.path().join("nope.wav"), TARGET_RATE).is_err());
    let junk = dir.path().join("junk.wav");
    std::fs::write(&junk, b"not audio at all").unwrap();
    assert!(decode_file(&junk, TARGET_RATE).is_err());
    assert!(probe_info(&junk).is_err());
}

#[test]
fn the_head_of_a_file_is_what_the_whole_starts_with() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(&dir, 2, 3 * SOURCE_RATE as usize);
    let audio = decode_file(&wav, 0).unwrap();
    let interleaved: Vec<f32> = (0..audio.frames)
        .flat_map(|frame| [audio.data[frame], audio.data[audio.frames + frame]])
        .collect();
    let mut paths = vec![wav];
    for (name, format) in [
        (
            "tone.flac",
            EncodeFormat::Flac {
                bits: FlacBits::Sixteen,
            },
        ),
        ("tone.mp3", EncodeFormat::Mp3 { kbps: 320 }),
    ] {
        let path = dir.path().join(name);
        encode_file(&path, &interleaved, 2, SOURCE_RATE, format).unwrap();
        paths.push(path);
    }
    for path in paths {
        for rate in [0, SOURCE_RATE, TARGET_RATE, 96_000] {
            let mut heads = Vec::new();
            let whole = decode_file_with_head(&path, rate, 1, |head| heads.push(head)).unwrap();
            assert_eq!(whole, decode_file(&path, rate).unwrap());
            assert_eq!(heads.len(), 1, "{}", path.display());
            let head = &heads[0];
            assert_eq!(head.sample_rate, whole.sample_rate);
            assert_eq!(head.frames, whole.sample_rate as usize);
            for channel in 0..2 {
                let of = |buffer: &studio_core::SampleBuffer| {
                    buffer.data[channel * buffer.frames..][..head.frames].to_vec()
                };
                assert!(of(head) == of(&whole), "{} at {rate}", path.display());
            }
        }
    }
}

#[test]
fn a_file_that_ends_within_the_head_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir, 1, FRAMES);
    let mut heads = 0;
    let whole = decode_file_with_head(&path, TARGET_RATE, 1, |_| heads += 1).unwrap();
    assert_eq!(heads, 0);
    assert_eq!(whole, decode_file(&path, TARGET_RATE).unwrap());
}
