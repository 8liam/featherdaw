use super::config::MAX_SLICES;
use super::{
    BeatTempo, OnsetSlicing, SliceMode, describe_segments, slice_points, syllable_spans,
    transient_frames,
};

const RATE: u32 = 44_100;

/// Decaying noise clicks at `times` seconds, over `secs` of silence.
fn clicks(times: &[f64], secs: f64) -> Vec<f32> {
    let mut samples = vec![0.0_f32; (secs * f64::from(RATE)) as usize];
    let mut state = 7_u32;
    for time in times {
        let start = (time * f64::from(RATE)).round() as usize;
        for offset in 0..(0.01 * f64::from(RATE)) as usize {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = state as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let decay = (-(offset as f32) / (0.002 * RATE as f32)).exp();
            if let Some(slot) = samples.get_mut(start + offset) {
                *slot = 0.8 * decay * noise;
            }
        }
    }
    samples
}

#[test]
fn click_train_transients_land_within_five_ms() {
    // Uneven spacing, so a grid could not pass by luck.
    let times = [0.0, 0.25, 0.61, 0.9, 1.3, 1.37, 1.8, 2.2];
    let found = transient_frames(&clicks(&times, 2.6), RATE, OnsetSlicing::default()).unwrap();
    assert_eq!(found.len(), times.len(), "found {found:?}");
    for (frame, time) in found.iter().zip(times) {
        let error_ms = (*frame as f64 / f64::from(RATE) - time).abs() * 1000.0;
        assert!(
            error_ms <= 5.0,
            "click at {time}s found {error_ms:.2} ms away"
        );
    }
}

#[test]
fn grid_mode_cuts_equal_parts() {
    let points = slice_points(&vec![0.1; 1600], RATE, SliceMode::Grid { slices: 8 }).unwrap();
    assert_eq!(points.starts, vec![0, 200, 400, 600, 800, 1000, 1200, 1400]);
    assert_eq!(points.frames, 1600);
    let capped = slice_points(&vec![0.1; 1600], RATE, SliceMode::Grid { slices: 999 }).unwrap();
    assert_eq!(capped.starts.len(), MAX_SLICES);
}

#[test]
fn silence_still_gives_one_slice() {
    let points = slice_points(
        &vec![0.0; 4410],
        RATE,
        SliceMode::Onsets(OnsetSlicing::default()),
    )
    .unwrap();
    assert_eq!(points.starts, vec![0]);
    assert!(slice_points(&[], RATE, SliceMode::Onsets(OnsetSlicing::default())).is_err());
    assert!(slice_points(&[0.0], 0, SliceMode::Onsets(OnsetSlicing::default())).is_err());
}

#[test]
fn sensitivity_and_shortest_slice_thin_the_transients() {
    // Loud hits every half second with quiet ones between them.
    let mut samples = clicks(&[0.0, 0.5, 1.0, 1.5], 2.0);
    for (at, quiet) in clicks(&[0.25, 0.75, 1.25, 1.75], 2.0).iter().enumerate() {
        samples[at] += quiet * 0.05;
    }
    let count = |sensitivity: f32, min_length_secs: f64| {
        let slicing = OnsetSlicing {
            sensitivity,
            min_length_secs,
        };
        transient_frames(&samples, RATE, slicing).unwrap().len()
    };
    assert_eq!(count(1.0, 0.0), 8);
    assert_eq!(count(0.2, 0.0), 4);
    // Half a second drops the quiet hits, 0.9 s every second loud one, and
    // the hit at 1.5 s leaves too short an end.
    assert_eq!(count(1.0, 0.49), 4);
    assert_eq!(count(1.0, 0.9), 2);
}

#[test]
fn beat_mode_steps_by_the_tempo_without_drifting() {
    // 3 beats at 137 BPM, and a few frames more than that.
    let beat = f64::from(RATE) * 60.0 / 137.0;
    let samples = vec![0.1; (beat * 3.0) as usize + 5];
    let mode = SliceMode::Beats {
        beats: 0.25,
        tempo: BeatTempo::Fixed(137.0),
    };
    let points = slice_points(&samples, RATE, mode).unwrap();
    assert_eq!(points.bpm, Some(137.0));
    assert_eq!(points.starts.len(), 12);
    for (index, start) in points.starts.iter().enumerate() {
        assert!((*start as f64 - index as f64 * beat / 4.0).abs() <= 0.5);
    }
}

#[test]
fn beat_mode_detects_the_tempo_and_falls_back_to_the_songs() {
    let times: Vec<f64> = (0..16).map(|index| f64::from(index) * 0.5).collect();
    let detect = SliceMode::Beats {
        beats: 1.0,
        tempo: BeatTempo::Detect {
            song_bpm: 100.0,
            beats_per_bar: 4.0,
        },
    };
    let points = slice_points(&clicks(&times, 8.0), RATE, detect).unwrap();
    assert!((points.bpm.unwrap() - 120.0).abs() < 0.5, "{points:?}");
    assert_eq!(points.starts.len(), 16);
    let silent = slice_points(&vec![0.0; RATE as usize * 6], RATE, detect).unwrap();
    assert_eq!(silent.bpm, Some(100.0));
    assert_eq!(silent.starts.len(), 10);
}

/// A sung-like phrase: one vowel-like tone per `(start, seconds, hz)`, with
/// soft edges and harmonics that fall off like a voice's.
fn syllables(notes: &[(f64, f64, f64)], secs: f64) -> Vec<f32> {
    let rate = f64::from(RATE);
    let mut samples = vec![0.0_f32; (secs * rate) as usize];
    for (start, length, hz) in notes {
        let first = (start * rate) as usize;
        let count = (length * rate) as usize;
        for offset in 0..count {
            let time = offset as f64 / rate;
            let edge = (time.min(length - time) / 0.015).min(1.0);
            let tone: f64 = (1..=6)
                .map(|n| {
                    let n = f64::from(n);
                    (std::f64::consts::TAU * hz * n * time).sin() / (n * n)
                })
                .sum();
            samples[first + offset] += (0.4 * edge * tone) as f32;
        }
    }
    samples
}

#[test]
fn syllables_are_found_with_their_ends_and_pitches() {
    // C3, E3, G3 and A3, with a pause before the last.
    let notes = [
        (0.10, 0.22, 130.81),
        (0.36, 0.20, 164.81),
        (0.60, 0.25, 196.00),
        (1.30, 0.30, 220.00),
    ];
    let samples = syllables(&notes, 2.0);
    let points = slice_points(
        &samples,
        RATE,
        SliceMode::Syllables(OnsetSlicing::default()),
    )
    .unwrap();
    let spans = points.spans();
    assert_eq!(spans.len(), notes.len(), "{points:?}");
    let secs = |frame: u64| frame as f64 / f64::from(RATE);
    for (span, (start, length, _)) in spans.iter().zip(notes) {
        assert!((secs(span.start) - start).abs() < 0.025, "{span:?}");
        assert!((secs(span.end) - start - length).abs() < 0.03, "{span:?}");
    }
    let pitches: Vec<u8> = describe_segments(&samples, RATE, &spans)
        .iter()
        .map(|segment| segment.pitch.as_ref().unwrap().midi)
        .collect();
    assert_eq!(pitches, [48, 52, 55, 57]);
}

#[test]
fn a_legato_note_change_starts_a_syllable() {
    // One breath: the second note starts as the first ends.
    let samples = syllables(&[(0.0, 0.4, 146.83), (0.39, 0.4, 220.0)], 0.9);
    let spans = syllable_spans(&samples, RATE, OnsetSlicing::default()).unwrap();
    assert_eq!(spans.len(), 2, "{spans:?}");
}

#[test]
fn a_held_note_is_one_syllable_and_silence_is_none() {
    let held = syllables(&[(0.2, 1.2, 174.61)], 1.6);
    let spans = syllable_spans(&held, RATE, OnsetSlicing::default()).unwrap();
    assert_eq!(spans.len(), 1, "{spans:?}");
    let silent = syllable_spans(&vec![0.0; 44_100], RATE, OnsetSlicing::default()).unwrap();
    assert!(silent.is_empty());
}
