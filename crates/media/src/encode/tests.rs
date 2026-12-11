use super::*;
use crate::MediaError;
use crate::decode_file;

const RATE: u32 = 44_100;
const LEVEL: f32 = 0.5;

/// One second of a stereo sine.
fn tone() -> Vec<f32> {
    (0..RATE)
        .flat_map(|frame| {
            let value = LEVEL * (std::f32::consts::TAU * 440.0 * frame as f32 / RATE as f32).sin();
            [value, value]
        })
        .collect()
}

fn round_trip(format: EncodeFormat, name: &str) -> (usize, f32) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join(name);
    encode_file(&path, &tone(), 2, RATE, format).expect("encode");
    let decoded = decode_file(&path, RATE).expect("decode");
    assert_eq!(decoded.channels, 2);
    let peak = decoded
        .data
        .iter()
        .fold(0.0_f32, |peak, s| peak.max(s.abs()));
    (decoded.frames, peak)
}

#[test]
fn flac_round_trip_is_exact_in_length_and_close_in_level() {
    let (frames, peak) = round_trip(
        EncodeFormat::Flac {
            bits: FlacBits::TwentyFour,
        },
        "tone.flac",
    );
    assert_eq!(frames, RATE as usize);
    assert!((peak - LEVEL).abs() < 1e-4, "{peak}");
}

#[test]
fn mp3_round_trip_keeps_length_and_level() {
    let (frames, peak) = round_trip(EncodeFormat::Mp3 { kbps: 192 }, "tone.mp3");
    // Encoder delay and frame padding may add up to about three frames.
    assert!(frames.abs_diff(RATE as usize) <= 3 * 1_152, "{frames}");
    assert!((peak - LEVEL).abs() < 0.05, "{peak}");
}

#[test]
fn ogg_round_trip_keeps_length_and_level() {
    let (frames, peak) = round_trip(EncodeFormat::Ogg { quality: 6.0 }, "tone.ogg");
    assert!(frames.abs_diff(RATE as usize) <= 64, "{frames}");
    assert!((peak - LEVEL).abs() < 0.05, "{peak}");
}

#[test]
fn mp3_rejects_rates_layer_three_cannot_store() {
    let dir = tempfile::tempdir().expect("temp dir");
    let error = encode_file(
        &dir.path().join("hi.mp3"),
        &[0.0; 16],
        2,
        96_000,
        EncodeFormat::Mp3 { kbps: 320 },
    )
    .expect_err("96 kHz");
    assert!(matches!(
        error,
        MediaError::UnsupportedRate { rate: 96_000, .. }
    ));
}
