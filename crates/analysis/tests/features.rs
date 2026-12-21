//! Accuracy checks on synthesized audio. Run with `--nocapture` to see measured values.

mod common;

use common::{RATE, chord, click_track, kick, noise_burst};
use studio_analysis::features::{chromagram, estimate_key, integrated_loudness, onset_analysis};
use studio_analysis::{Mode, PitchClass, Playback, SampleClass, analyze_samples};

const A: u8 = 9;
const C: u8 = 0;

#[test]
fn click_track_reads_120_bpm() {
    let samples = click_track(120.0, 10.0);
    let analysis = analyze_samples(&samples, RATE).unwrap();
    let tempo = analysis.tempo.unwrap();
    println!(
        "click 120: bpm {:.2} conf {:.2} onsets {} playback {:?}",
        tempo.bpm, tempo.confidence, analysis.onset_count, analysis.playback
    );
    assert!((tempo.bpm - 120.0).abs() <= 1.0, "bpm {}", tempo.bpm);
    assert_eq!(analysis.onset_count, 20);
    assert_eq!(analysis.playback, Playback::Loop);
    assert_eq!(analysis.class, SampleClass::Loop);
}

#[test]
fn other_tempos_stay_close() {
    for bpm in [90.0, 128.0, 174.0] {
        let samples = click_track(bpm, 12.0);
        let tempo = analyze_samples(&samples, RATE).unwrap().tempo.unwrap();
        println!(
            "click {bpm}: bpm {:.2} conf {:.2}",
            tempo.bpm, tempo.confidence
        );
        assert!(
            (tempo.bpm - bpm).abs() <= 1.0,
            "wanted {bpm}, got {}",
            tempo.bpm
        );
    }
}

#[test]
fn a_minor_chord_reads_a_minor_or_c_major() {
    let samples = chord(&[220.0, 261.63, 329.63], 3.0);
    let key = estimate_key(&chromagram(&samples, RATE).unwrap()).unwrap();
    println!("A minor triad: {key} conf {:.2}", key.confidence);
    let a_minor = key.tonic == PitchClass(A) && key.mode == Mode::Minor;
    let c_major = key.tonic == PitchClass(C) && key.mode == Mode::Major;
    assert!(a_minor || c_major, "got {key}");
    let analysis = analyze_samples(&samples, RATE).unwrap();
    println!(
        "A minor triad class {:?} onsets {} {:?}",
        analysis.class, analysis.onset_count, analysis.features
    );
    assert_eq!(analysis.class, SampleClass::Tonal);
}

#[test]
fn decaying_low_sine_is_a_kick() {
    let analysis = analyze_samples(&kick(0.5), RATE).unwrap();
    println!("kick: {:?} {:?}", analysis.class, analysis.features);
    assert_eq!(analysis.playback, Playback::OneShot);
    assert_eq!(analysis.class, SampleClass::Kick);
}

#[test]
fn short_noise_burst_is_a_hat() {
    let analysis = analyze_samples(&noise_burst(0.2, 0.03), RATE).unwrap();
    println!("hat: {:?} {:?}", analysis.class, analysis.features);
    assert!(matches!(
        analysis.class,
        SampleClass::Hat | SampleClass::Cymbal
    ));
}

#[test]
fn long_noise_burst_is_a_cymbal() {
    let analysis = analyze_samples(&noise_burst(2.0, 0.4), RATE).unwrap();
    println!("cymbal: {:?} {:?}", analysis.class, analysis.features);
    assert!(matches!(
        analysis.class,
        SampleClass::Hat | SampleClass::Cymbal
    ));
}

#[test]
fn full_scale_sine_loudness_is_near_reference() {
    // BS.1770: a 997 Hz sine at 0 dBFS on one channel reads about -3.01 LUFS.
    let samples: Vec<f32> = (0..RATE * 3)
        .map(|index| (std::f32::consts::TAU * 997.0 * index as f32 / RATE as f32).sin())
        .collect();
    let lufs = integrated_loudness(&samples, RATE).unwrap();
    println!("997 Hz full scale: {lufs:.2} LUFS");
    assert!((lufs + 3.01).abs() < 0.1, "lufs {lufs}");
    assert!(integrated_loudness(&samples[..1000], RATE).is_none());
}

#[test]
fn silence_has_finite_fields_and_no_estimates() {
    let analysis = analyze_samples(&vec![0.0; RATE as usize], RATE).unwrap();
    assert_eq!(analysis.onset_count, 0);
    assert!(analysis.tempo.is_none());
    assert!(analysis.key.is_none());
    assert!(analysis.loudness_lufs.is_none());
    assert!(analysis.peak_dbfs.is_finite() && analysis.rms_dbfs.is_finite());
    let onsets = onset_analysis(&[], RATE).unwrap();
    assert!(onsets.onset_times.is_empty());
}

#[test]
fn bad_input_is_an_error() {
    assert!(analyze_samples(&[], RATE).is_err());
    assert!(analyze_samples(&[0.1; 100], 0).is_err());
}

#[test]
fn stereo_buffer_loudness_sums_channel_power() {
    // Dual mono reads 3 dB over one channel, as a BS.1770 meter shows it.
    let tone: Vec<f32> = (0..RATE * 3)
        .map(|index| 0.5 * (std::f32::consts::TAU * 997.0 * index as f32 / RATE as f32).sin())
        .collect();
    let one = integrated_loudness(&tone, RATE).unwrap();
    let buffer = studio_core::SampleBuffer {
        sample_rate: RATE,
        channels: 2,
        frames: tone.len(),
        data: [tone.clone(), tone].concat().into_boxed_slice(),
    };
    let stereo = studio_analysis::analyze_buffer(&buffer)
        .unwrap()
        .loudness_lufs
        .unwrap();
    assert!((stereo - one - 3.01).abs() < 0.05, "{stereo} vs {one}");
}

#[test]
fn tempo_folds_toward_a_known_tempo() {
    let half = studio_analysis::TempoEstimate {
        bpm: 95.0,
        confidence: 0.5,
    };
    assert_eq!(half.folded_toward(190.0).bpm, 190.0);
    assert_eq!(half.folded_toward(48.0).bpm, 47.5);
    assert_eq!(half.folded_toward(110.0).bpm, 95.0);
    assert_eq!(half.folded_toward(0.0).bpm, 95.0);
}

fn mono_buffer(samples: Vec<f32>) -> studio_core::SampleBuffer {
    studio_core::SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames: samples.len(),
        data: samples.into(),
    }
}

#[test]
fn a_loop_reads_the_tempo_it_was_recorded_at_in_whole_bars() {
    // Four bars of 4/4 at 100 BPM.
    let four_bars = mono_buffer(click_track(100.0, 9.6));
    let bpm = studio_analysis::loop_tempo(&four_bars, 4.0, 120.0).unwrap();
    println!("loop 100: {bpm:.3}");
    assert!((bpm - 100.0).abs() < 1e-6, "{bpm}");
    // Two bars at 87 BPM, fitted to a 170 BPM song: folded up to 174.
    let two_bars = mono_buffer(click_track(87.0, 2.0 * 4.0 * 60.0 / 87.0));
    let bpm = studio_analysis::loop_tempo(&two_bars, 4.0, 170.0).unwrap();
    println!("loop 87 at 170: {bpm:.3}");
    assert!((bpm - 174.0).abs() < 1e-3, "{bpm}");
    let silence = mono_buffer(vec![0.0; RATE as usize * 4]);
    assert!(studio_analysis::loop_tempo(&silence, 4.0, 120.0).is_none());
}
