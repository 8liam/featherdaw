use std::sync::Arc;
use std::time::Instant;

use realfft::RealFftPlanner;

use super::analysis::analyze;
use super::bank;
use super::config::*;
use super::filament::test_instance;
use super::params::{CUTOFF, SOURCE};
use super::sources::GENERATED_MAPS;
use super::spectrum::{Partials, Synth};
use super::{
    FILAMENT_ID, analyze_resynthesis, check_resynthesis, is_picture, resynthesis_pending,
    set_resynthesis,
};
use crate::builtin::probe::*;
use crate::preset::factory_entries;
use crate::{
    Event, EventKind, NoteEvent, ParamId, ProcessSetup, ProcessorConfig, ProcessorId,
    ProcessorInstance, ProcessorState, Registry, TransportInfo,
};

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&s| f64::from(s).powi(2)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

/// The strongest frequency within a semitone of `near`, from the phase two
/// windows of `samples` a few cycles apart: good to a thousandth of a cent
/// on a steady tone.
fn measured_hz(samples: &[f32], rate: f64, near: f64) -> f64 {
    let length = samples.len() / 2;
    let mut hz = near;
    // Each round leans on the last estimate.
    for _ in 0..4 {
        let at = |start: usize| {
            let (mut re, mut im) = (0.0, 0.0);
            for (n, sample) in samples[start..start + length].iter().enumerate() {
                let hann = 0.5 - 0.5 * (std::f64::consts::TAU * n as f64 / length as f64).cos();
                let phase = std::f64::consts::TAU * hz * (start + n) as f64 / rate;
                re += f64::from(*sample) * hann * phase.cos();
                im -= f64::from(*sample) * hann * phase.sin();
            }
            im.atan2(re)
        };
        let gap = length / 8;
        let turn = (at(gap) - at(0)) / std::f64::consts::TAU;
        hz += (turn - turn.round()) * rate / gap as f64;
    }
    hz
}

fn cents(observed: f64, expected: f64) -> f64 {
    1_200.0 * (observed / expected).log2()
}

fn tone(hz: f64, amp: f64, rate: f64, seconds: f64) -> Vec<f64> {
    (0..(rate * seconds) as usize)
        .map(|n| amp * (std::f64::consts::TAU * hz * n as f64 / rate).sin())
        .collect()
}

/// Steps, levels and phases of `count` harmonics well below Nyquist.
fn stack(count: usize) -> [Vec<f32>; 3] {
    let step = |n: usize| 0.45 * (n + 1) as f32 / count as f32;
    [
        (0..count).map(step).collect(),
        (0..count).map(|n| 0.1 / (n + 1) as f32).collect(),
        (0..count).map(|n| (n as f32 * 0.618).fract()).collect(),
    ]
}

#[test]
fn the_spectrum_matches_a_bank_of_sines() {
    let mut synth = Synth::new(f64::from(RATE));
    let hop = synth.hop();
    for count in [1, 7, 64, 300] {
        let [mut step, amp, start] = stack(count);
        // A partial whose lobe wraps round zero.
        step[0] = 0.0007;
        let (mut ready, mut overlap) = (vec![0.0; hop], vec![0.0; hop]);
        let mut made = Vec::new();
        for frame in 0..12 {
            let phase: Vec<f32> = start
                .iter()
                .zip(&step)
                .map(|(phase, step)| (phase + step * (frame * hop) as f32).fract())
                .collect();
            synth.clear();
            let partials = Partials {
                step: &step,
                amp: &amp,
                phase: &phase,
            };
            synth.add(&partials, [1.0, 0.0]);
            synth.finish(0, &mut ready, &mut overlap);
            if frame > 0 {
                made.extend_from_slice(&ready);
            }
        }
        let (mut left, mut right) = (vec![0.0; made.len()], vec![0.0; made.len()]);
        let mut sums = vec![[0.0; bank::LANES]; made.len()];
        let partials = Partials {
            step: &step,
            amp: &amp,
            phase: &start,
        };
        bank::add(
            &partials,
            &amp,
            [1.0, 0.0],
            &mut sums,
            [&mut left, &mut right],
        );
        let error: Vec<f32> = made.iter().zip(&left).map(|(a, b)| a - b).collect();
        let db = 20.0 * (rms(&error) / rms(&left)).log10();
        println!("{count} partials: {db:.1} dB of error");
        assert!(db < -60.0, "{count} partials: {db:.1} dB");
    }
}

#[test]
#[ignore = "timing, run by hand in release"]
fn engine_speed() {
    const HOPS: usize = 2_000;
    let mut synth = Synth::new(f64::from(RATE));
    let hop = synth.hop();
    for count in [64, 128, 256, 512] {
        let [step, amp, phase] = stack(count);
        let partials = Partials {
            step: &step,
            amp: &amp,
            phase: &phase,
        };
        let (mut left, mut right) = (vec![0.0; hop], vec![0.0; hop]);
        let (mut a, mut b) = (vec![0.0; hop], vec![0.0; hop]);
        let mut sums = vec![[0.0; bank::LANES]; hop];
        let fastest = |run: &mut dyn FnMut()| {
            (0..7)
                .map(|_| {
                    let start = Instant::now();
                    for _ in 0..HOPS {
                        run();
                    }
                    start.elapsed().as_nanos() as f64 / (HOPS * hop) as f64
                })
                .fold(f64::MAX, f64::min)
        };
        let fft = fastest(&mut || {
            synth.clear();
            synth.add(std::hint::black_box(&partials), [0.7, 0.7]);
            synth.finish(0, &mut left, &mut a);
            synth.finish(1, &mut right, &mut b);
        });
        let bank = fastest(&mut || {
            bank::add(
                std::hint::black_box(&partials),
                &amp,
                [0.7, 0.7],
                &mut sums,
                [&mut left, &mut right],
            );
        });
        println!("{count} partials: inverse FFT {fft:.2}, bank {bank:.2} ns per sample per voice");
    }
}

/// Plays `key` from the start for `seconds` and checks the output is clean.
fn play(instance: &mut ProcessorInstance, seconds: f64, key: u8) -> [Vec<f32>; 2] {
    let events = [on(key, 0)];
    let audio = render(instance, frames(seconds), &events, TransportInfo::default());
    assert_clean(&audio);
    audio
}

fn source(name: &str) -> f64 {
    SOURCES
        .iter()
        .position(|source| *source == name)
        .expect(name) as f64
}

fn from_file(samples: &[f64], rate: f64) -> ProcessorInstance {
    test_instance(Some(Arc::new(analyze(rate, samples, &|_| {}))), RATE)
}

/// Energy of `samples` between two frequencies, under a Hann window.
fn band_energy(samples: &[f32], low: f64, high: f64) -> f64 {
    let length = samples.len();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(length);
    let mut input: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(n, &sample)| {
            let x = std::f64::consts::TAU * n as f64 / length as f64;
            f64::from(sample) * (0.5 - 0.5 * x.cos())
        })
        .collect();
    let mut output = fft.make_output_vec();
    fft.process(&mut input, &mut output).expect("fft");
    let bin = |hz: f64| (hz * length as f64 / f64::from(RATE)) as usize;
    let range = bin(low)..bin(high).min(output.len());
    output[range].iter().map(|bin| bin.norm_sqr()).sum::<f64>() / (length as f64).powi(2)
}

#[test]
fn a_resynthesized_tone_keeps_its_pitch_within_a_cent() {
    let mut worst = 0.0_f64;
    for (file_rate, play_rate) in [
        (44_100.0, 48_000),
        (48_000.0, 48_000),
        (96_000.0, 44_100),
        (22_050.0, 96_000),
    ] {
        for hz in [82.41, 220.0, 440.0, 987.77, 3_520.0, 7_040.0] {
            let map = analyze(file_rate, &tone(hz, 0.5, file_rate, 1.0), &|_| {});
            // The root is the tone, so its nearest key plays it a hair off
            // its own pitch: play it untuned, from a fixed root instead.
            let key = 69.0 + 12.0 * (hz / 440.0_f64).log2();
            let shown = 1_200.0 * (f64::from(map.root).exp2() / hz).log2();
            assert!(shown.abs() < 0.1, "{hz} Hz root is {shown:.3} cents off");
            let mut filament = test_instance(Some(Arc::new(map)), play_rate);
            set(&mut filament, "Freeze", 1.0);
            set(&mut filament, "Scan Position", 0.5);
            let nearest = key.round();
            let note = NoteEvent {
                fine_pitch: ((key - nearest) * 100.0) as f32,
                ..note(nearest as u8)
            };
            let events = [Event {
                offset: 0,
                kind: EventKind::NoteOn(note),
            }];
            let length = play_rate as usize;
            let audio = render(&mut filament, length, &events, TransportInfo::default());
            assert_clean(&audio);
            let found = measured_hz(&audio[0][length / 4..], f64::from(play_rate), hz);
            let off = cents(found, hz);
            worst = worst.max(off.abs());
            assert!(off.abs() < 1.0, "{hz} Hz came back {off:.3} cents off");
            assert!((rms(&audio[0][length / 4..]) - 0.5 * 0.7 * 0.9 / 2.0_f64.sqrt()).abs() < 0.01);
        }
    }
    println!("worst: {worst:.4} cents");
    assert!(worst < 0.1);
}

/// A sung-like tone: 12 harmonics gliding by `slide` semitones over its
/// length, with 5 Hz vibrato.
fn sung(root: f64, slide: f64, rate: f64, seconds: f64) -> Vec<f64> {
    let mut phase = 0.0;
    (0..(rate * seconds) as usize)
        .map(|n| {
            let t = n as f64 / rate;
            let vibrato = 0.3 * (std::f64::consts::TAU * 5.0 * t).sin();
            let semitones = slide * (t / seconds - 0.5) + vibrato;
            phase += root * (semitones / 12.0).exp2() / rate;
            (1..=12)
                .map(|n| 0.2 / n as f64 * (std::f64::consts::TAU * phase * n as f64).sin())
                .sum()
        })
        .collect()
}

#[test]
fn a_melody_plays_across_the_keys_or_flattens_to_one_note() {
    let samples = sung(220.0, 6.0, 48_000.0, 2.0);
    let map = analyze(48_000.0, &samples, &|_| {});
    let root = f64::from(map.root).exp2();
    assert!(cents(root, 220.0).abs() < 40.0, "root {root}");
    // Its own key and speed: the glide is there.
    let mut filament = test_instance(Some(Arc::new(map)), RATE);
    let audio = play(&mut filament, 2.0, 57);
    let glide = |audio: &[f32]| {
        let first = pitch(&audio[frames(0.2)..frames(0.4)], 200.0);
        let last = pitch(&audio[frames(1.6)..frames(1.8)], 240.0);
        cents(last, first)
    };
    assert!(
        (glide(&audio[0]) - 420.0).abs() < 60.0,
        "{}",
        glide(&audio[0])
    );
    // Flattened, an octave up: one steady note.
    set(&mut filament, "Pitch Follow", 0.0);
    filament.processor.reset();
    let audio = play(&mut filament, 2.0, 69);
    for start in [0.3, 0.9, 1.5] {
        let found = pitch(&audio[0][frames(start)..frames(start + 0.2)], 440.0);
        assert_pitch(found, 440.0, 4.0);
    }
}

#[test]
fn speed_stretches_time_and_freeze_stops_it_without_moving_the_pitch() {
    // A tone that goes silent halfway.
    let mut samples = tone(440.0, 0.5, 48_000.0, 1.0);
    let half = samples.len() / 2;
    samples[half..].fill(0.0);
    let heard = |params: &[(&str, f64)]| {
        let mut filament = from_file(&samples, 48_000.0);
        // The hard edges of the tone are clicks, which count as noise.
        set(&mut filament, "Noise Balance", -1.0);
        set(&mut filament, "Scan Mode", 0.0);
        for &(name, value) in params {
            set(&mut filament, name, value);
        }
        let audio = play(&mut filament, 2.0, 69);
        let found = pitch(&audio[0][frames(0.05)..frames(0.2)], 440.0);
        assert_pitch(found, 440.0, 1.0);
        audio[0]
            .iter()
            .rposition(|sample| sample.abs() > 0.05)
            .map_or(0.0, |last| last as f64 / f64::from(RATE))
    };
    assert!((heard(&[]) - 0.5).abs() < 0.05);
    assert!((heard(&[("Scan Speed", 0.5)]) - 1.0).abs() < 0.08);
    assert!((heard(&[("Scan Speed", 2.0)]) - 0.25).abs() < 0.05);
    assert!(heard(&[("Freeze", 1.0)]) > 1.9);
}

#[test]
fn noise_and_partials_are_told_apart_and_balanced() {
    let hiss: Vec<f64> = crate::builtin::test_support::noise(0.5, 48_000, 11)
        .into_iter()
        .map(f64::from)
        .collect();
    let level = (hiss.iter().map(|s| s * s).sum::<f64>() / hiss.len() as f64).sqrt();
    let at = |samples: &[f64], balance: f64| {
        let mut filament = from_file(samples, 48_000.0);
        set(&mut filament, "Noise Balance", balance);
        set(&mut filament, "Level", 1.0);
        let audio = play(&mut filament, 0.8, 60);
        rms(&audio[0][frames(0.1)..]) / f64::from(VOICE_GAIN)
    };
    let (whole, partials, noise) = (at(&hiss, 0.0), at(&hiss, -1.0), at(&hiss, 1.0));
    println!("noise {level:.3}: all {whole:.3}, partials {partials:.3}, noise {noise:.3}");
    assert!((whole / level - 1.0).abs() < 0.2, "{whole} for {level}");
    assert!(
        partials < noise * 0.35,
        "{partials} of partials, {noise} noise"
    );
    let clean = tone(440.0, 0.5, 48_000.0, 1.0);
    assert!(at(&clean, 1.0) < 1e-3, "a pure tone has noise");
    assert!(at(&clean, -1.0) > 0.3);
}

#[test]
fn formants_stay_or_move_on_their_own() {
    // The Voice source an octave up: kept formants hold the balance of the
    // spectrum, unkept ones carry it up.
    let centre = |params: &[(&str, f64)], key: u8| {
        let mut filament = instance(FILAMENT_ID);
        for (name, value) in [
            ("Source", source("Choir")),
            ("Freeze", 1.0),
            ("Noise Balance", -1.0),
        ] {
            set(&mut filament, name, value);
        }
        for &(name, value) in params {
            set(&mut filament, name, value);
        }
        let audio = play(&mut filament, 0.6, key);
        let tail = &audio[0][frames(0.1)..];
        band_energy(tail, 1_500.0, 8_000.0) / band_energy(tail, 50.0, 1_500.0)
    };
    let own = centre(&[], 48);
    let carried = centre(&[], 60);
    let kept = centre(&[("Formant Keep", 1.0)], 60);
    let raised = centre(&[("Formant Shift", 7.0)], 48);
    println!("own {own:.4}, carried {carried:.4}, kept {kept:.4}, raised {raised:.4}");
    assert!(carried > own * 3.0, "{own} {carried}");
    assert!(kept < carried * 0.5, "{kept} {carried}");
    assert!(raised > own * 1.5, "{own} {raised}");
}

#[test]
fn the_spectral_tools_do_what_they_say() {
    let saw = |params: &[(&str, f64)]| {
        let mut filament = instance(FILAMENT_ID);
        for &(name, value) in params {
            set(&mut filament, name, value);
        }
        let [left, _] = play(&mut filament, 0.6, 57);
        left[frames(0.1)..].to_vec()
    };
    let harmonic = |samples: &[f32], n: f64| {
        let hz = 220.0 * n;
        band_energy(samples, hz - 40.0, hz + 40.0).sqrt()
    };
    let plain = saw(&[]);
    // A saw's harmonics fall as 1/n.
    let ratio = harmonic(&plain, 4.0) / harmonic(&plain, 1.0);
    assert!((ratio - 0.25).abs() < 0.02, "{ratio}");
    // The limit keeps the first eight.
    let few = saw(&[("Partials", 8.0)]);
    assert!(harmonic(&few, 9.0) < harmonic(&plain, 9.0) * 1e-3);
    assert!((harmonic(&few, 8.0) / harmonic(&plain, 8.0) - 1.0).abs() < 0.05);
    // The drawn filter cuts from its fourth point up.
    let drawn = saw(&[
        ("Shape 4 Gain", SHAPE_DB.0),
        ("Shape 5 Gain", SHAPE_DB.0),
        ("Shape 6 Gain", SHAPE_DB.0),
    ]);
    assert!(harmonic(&drawn, 45.0) < harmonic(&plain, 45.0) * 0.01);
    assert!((harmonic(&drawn, 2.0) / harmonic(&plain, 2.0) - 1.0).abs() < 0.05);
    // The comb at half a cycle a harmonic takes out every other one.
    let combed = saw(&[
        ("Ripple Mode", 1.0),
        ("Ripple Depth", 1.0),
        ("Ripple Density", 4.0),
        ("Ripple Rate", 0.0),
    ]);
    assert!(harmonic(&combed, 3.0) < harmonic(&plain, 3.0) * 0.01);
    assert!((harmonic(&combed, 4.0) / harmonic(&plain, 4.0) - 1.0).abs() < 0.05);
    // The cutoff is 3 dB down at its corner.
    let filtered = saw(&[("Cutoff", 880.0)]);
    let corner = harmonic(&filtered, 4.0) / harmonic(&plain, 4.0);
    assert!((corner - 0.707).abs() < 0.03, "{corner}");
    // A stretch moves the second harmonic to 2^(1 + 0.25) times the first.
    let stretched = saw(&[("Harmonic Stretch", 1.0)]);
    let second = harmonic(&stretched, 2.0_f64.powf(1.25)) / harmonic(&plain, 2.0);
    assert!((second - 1.0).abs() < 0.05, "{second}");
}

#[test]
fn blur_smears_and_unison_widens() {
    let tail = |blur: f64| {
        let mut samples = tone(440.0, 0.5, 48_000.0, 1.0);
        samples[12_000..].fill(0.0);
        let mut filament = from_file(&samples, 48_000.0);
        set(&mut filament, "Noise Balance", -1.0);
        set(&mut filament, "Blur", blur);
        let audio = play(&mut filament, 0.8, 69);
        assert_pitch(
            pitch(&audio[0][frames(0.1)..frames(0.2)], 440.0),
            440.0,
            1.0,
        );
        rms(&audio[0][frames(0.35)..frames(0.5)])
    };
    assert!(tail(0.0) < 1e-3);
    assert!(tail(300.0) > 0.05);
    let mut filament = instance(FILAMENT_ID);
    let [left, right] = play(&mut filament, 0.3, 60);
    assert_eq!(left, right);
    set(&mut filament, "Unison", 5.0);
    let [left, right] = play(&mut filament, 0.3, 60);
    assert_ne!(left, right);
}

#[test]
fn every_source_is_clean_across_the_keys() {
    for (index, name) in SOURCES.iter().enumerate() {
        let mut filament = instance(FILAMENT_ID);
        set(&mut filament, "Source", index as f64);
        set(&mut filament, "Unison", 3.0);
        let events = [on(12, 0), on(60, 0), on(120, 500), off(60, frames(0.4))];
        let audio = render(
            &mut filament,
            frames(1.0),
            &events,
            TransportInfo::default(),
        );
        assert_clean(&audio);
        assert!(rms(&audio[0]) > 0.01, "{name} is silent");
    }
}

#[test]
fn long_releases_and_smears_never_go_denormal() {
    let mut filament = instance(FILAMENT_ID);
    for (name, value) in [("Blur", 50.0), ("Amp Release", 400.0), ("Cutoff", 40.0)] {
        set(&mut filament, name, value);
    }
    let events = [on(96, 0), off(96, frames(0.1))];
    let audio = render(
        &mut filament,
        frames(3.0),
        &events,
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert!(audio[0][frames(1.0)..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn notes_start_on_their_sample_and_channels_bend_apart() {
    let mut filament = instance(FILAMENT_ID);
    let audio = render(
        &mut filament,
        2_000,
        &[on(84, 777)],
        TransportInfo::default(),
    );
    assert!(audio[0][..777].iter().all(|sample| *sample == 0.0));
    assert!(audio[0][777..800].iter().any(|sample| *sample != 0.0));

    let mut filament = instance(FILAMENT_ID);
    set(&mut filament, "Partials", 1.0);
    let events = [
        Event {
            offset: 0,
            kind: EventKind::PitchBend {
                channel: 3,
                value: 1.0,
            },
        },
        Event {
            offset: 0,
            kind: EventKind::NoteOn(NoteEvent {
                channel: 3,
                ..note(69)
            }),
        },
        on(57, 0),
    ];
    let audio = render(
        &mut filament,
        frames(0.5),
        &events,
        TransportInfo::default(),
    );
    let bent = 440.0 * 2.0_f64.powf(2.0 / 12.0);
    let level = |hz: f64| band_energy(&audio[0], hz - 15.0, hz + 15.0);
    assert!(level(bent) > 100.0 * level(440.0));
    assert!(level(220.0) > 100.0 * level(220.0 * bent / 440.0));
}

#[test]
fn the_matrix_and_glide_move_the_sound() {
    let render_with = |params: &[(&str, f64)]| {
        let mut filament = instance(FILAMENT_ID);
        for &(name, value) in params {
            set(&mut filament, name, value);
        }
        render(
            &mut filament,
            frames(0.4),
            &[on(48, 0), on(60, 4_000)],
            TransportInfo::default(),
        )
    };
    let plain = render_with(&[("Source", 3.0), ("Unison", 2.0), ("Ripple Depth", 0.3)]);
    for (dest, name) in MOD_DESTINATIONS.iter().enumerate().skip(1) {
        let moved = render_with(&[
            ("Source", 3.0),
            ("Unison", 2.0),
            ("Ripple Depth", 0.3),
            // Something for the shape to scale down.
            ("Shape 3 Gain", if dest == DEST_SHAPE { -30.0 } else { 0.0 }),
            ("Mod 1 Source", 2.0),
            ("Mod 1 Destination", dest as f64),
            ("Mod 1 Amount", 0.8),
        ]);
        assert_clean(&moved);
        assert_ne!(plain, moved, "{name} does nothing");
    }
    assert_ne!(plain, render_with(&[("Source", 3.0), ("Glide", 200.0)]));
}

#[test]
fn generated_sources_build_quickly_and_are_level() {
    for (map, name) in GENERATED_MAPS.iter().zip(SOURCES) {
        assert!(map.slots > 0 && map.slots <= MAX_PARTIALS, "{name}");
        assert!(map.seconds > 0.0, "{name}");
    }
}

/// A Filament made from a saved state, as a project makes one.
fn from_state(state: &ProcessorState) -> ProcessorInstance {
    let mut config = ProcessorConfig::new(ProcessorId::new(FILAMENT_ID));
    config.state = state.clone();
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    Registry::with_builtins()
        .instantiate(&config, &setup)
        .expect("builds")
}

#[test]
fn a_file_loads_keeps_its_place_and_survives_going_missing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Tone.wav");
    let samples: Vec<i16> = tone(330.0, 0.5, f64::from(RATE), 0.5)
        .iter()
        .map(|sample| (sample * f64::from(i16::MAX)) as i16)
        .collect();
    crate::builtin::param_edge_tests::write_wav(&path, &samples);
    check_resynthesis(&path).expect("reads");
    let mut state = ProcessorState::default();
    state.set_param(ParamId(CUTOFF as u32), Some(9_000.0));
    set_resynthesis(&mut state, &path);
    // Loading plays the file and keeps the other parameters.
    let value = |id: usize| {
        let id = ParamId(id as u32);
        state.params.iter().find(|p| p.id == id).map(|p| p.value)
    };
    assert_eq!(value(SOURCE), Some(SOURCE_FILE as f64));
    assert_eq!(value(CUTOFF), Some(9_000.0));
    let mut filament = from_state(&state);
    assert_eq!(filament.controller.save_blob(), Some(state.blob.clone()));
    assert!(filament.controller.imported_frames(0).is_some());
    // Auto Root puts the file's pitch on whatever key plays it.
    let audio = play(&mut filament, 0.4, 69);
    assert_pitch(pitch(&audio[0][frames(0.1)..], 440.0), 440.0, 1.0);
    std::fs::remove_file(&path).expect("removes");
    assert!(check_resynthesis(&path).is_err());
    let mut lost = from_state(&state);
    assert_eq!(lost.controller.save_blob(), Some(state.blob.clone()));
    assert!(peak(&play(&mut lost, 0.2, 60)[0]) > 0.01);
}

/// How long a file takes to analyze, in whatever build runs it.
#[test]
#[ignore = "timing, run by hand"]
fn analysis_time() {
    let dir = tempfile::tempdir().expect("temp dir");
    for seconds in [10.0, 60.0] {
        let path = dir.path().join("Voice.wav");
        let samples: Vec<i16> = sung(220.0, 6.0, f64::from(RATE), seconds)
            .iter()
            .map(|sample| (sample * f64::from(i16::MAX)) as i16)
            .collect();
        crate::builtin::param_edge_tests::write_wav(&path, &samples);
        let start = Instant::now();
        let passed = std::cell::RefCell::new(Vec::new());
        analyze_resynthesis(&path, &|share| {
            passed.borrow_mut().push((share, start.elapsed()));
        })
        .expect("analyzes");
        let total = start.elapsed().as_secs_f64();
        println!("{seconds} s file: {total:.2} s");
        for mark in [0.0, SPECTRA_DONE, MELODY_DONE] {
            let passed = passed.borrow();
            let at = passed.iter().find(|(share, _)| *share >= mark);
            let share = at.map_or(1.0, |(_, at)| at.as_secs_f64() / total);
            println!("  progress {mark}: {share:.2} of the time");
        }
    }
}

#[test]
fn a_read_file_is_not_pending_and_progress_only_rises() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Tone.wav");
    assert!(!resynthesis_pending(&path), "a missing file");
    crate::builtin::param_edge_tests::write_wav(&path, &[8_000; 12_000]);
    assert!(resynthesis_pending(&path));
    let passed = std::cell::RefCell::new(vec![0.0]);
    analyze_resynthesis(&path, &|share| passed.borrow_mut().push(share)).expect("analyzes");
    let passed = passed.into_inner();
    assert!(passed.len() > 10 && passed.is_sorted());
    assert!(passed.iter().all(|share| (0.0..=1.0).contains(share)));
    assert!(!resynthesis_pending(&path));
    // A changed file is read again, and one that fails is not tried twice.
    std::fs::write(&path, b"not audio").expect("writes");
    assert!(resynthesis_pending(&path));
    assert!(analyze_resynthesis(&path, &|_| {}).is_err());
    assert!(!resynthesis_pending(&path));
    assert!(check_resynthesis(&path).is_err());
}

#[test]
fn a_song_full_of_files_reads_each_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let paths: Vec<_> = (0..24)
        .map(|index| dir.path().join(format!("{index}.wav")))
        .collect();
    for path in &paths {
        crate::builtin::param_edge_tests::write_wav(path, &[8_000; 4_800]);
        check_resynthesis(path).expect("reads");
    }
    assert!(!paths.iter().any(|path| resynthesis_pending(path)));
}

/// Writes an 8-bit grey PNG.
fn write_png(path: &std::path::Path, width: u32, height: u32, pixels: &[u8]) {
    let file = std::fs::File::create(path).expect("creates");
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(pixels).expect("pixels");
}

#[test]
fn a_picture_plays_its_rows_as_harmonics() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Rows.png");
    // Harmonic 2 in the left half, harmonic 5 in the right.
    let (width, height) = (64, 16);
    let mut pixels = vec![0; width * height];
    pixels[(height - 2) * width..][..width / 2].fill(255);
    pixels[(height - 5) * width + width / 2..][..width / 2].fill(255);
    write_png(&path, width as u32, height as u32, &pixels);
    assert!(is_picture(&path));
    let mut state = ProcessorState::default();
    set_resynthesis(&mut state, &path);
    let mut filament = from_state(&state);
    set(&mut filament, "Scan Mode", 0.0);
    let audio = play(&mut filament, 4.0, 57);
    let level = |from: f64, n: f64| {
        let part = &audio[0][frames(from)..frames(from + 0.5)];
        band_energy(part, 220.0 * n - 40.0, 220.0 * n + 40.0)
    };
    assert!(level(0.5, 2.0) > 1e4 * level(0.5, 5.0));
    assert!(level(3.0, 5.0) > 1e4 * level(3.0, 2.0));
    let black = dir.path().join("Black.png");
    write_png(&black, 8, 8, &[0; 64]);
    assert!(check_resynthesis(&black).is_err());
    std::fs::write(&black, b"not a picture").expect("writes");
    assert!(check_resynthesis(&black).is_err());
}

#[test]
fn factory_presets_play_the_same_twice_with_headroom() {
    for entry in factory_entries().filter(|entry| entry.processor == FILAMENT_ID) {
        let preset = entry.build(&Registry::with_builtins()).expect("builds");
        let key = if entry.name.contains("Growl") { 36 } else { 60 };
        let audio = || {
            let mut filament = from_state(&preset.config.state);
            let events = [on(key, 0), off(key, frames(1.5))];
            render(
                &mut filament,
                frames(2.0),
                &events,
                TransportInfo {
                    playing: true,
                    tempo: 120.0,
                    ..TransportInfo::default()
                },
            )
        };
        let (a, b) = (audio(), audio());
        assert_clean(&a);
        assert_eq!(a, b, "{}", entry.name);
        let peak = peak(&a[0]);
        println!("{}: peak {peak:.3}, RMS {:.3}", entry.name, rms(&a[0]));
        assert!(
            (0.08..0.7).contains(&peak),
            "{} peaks at {peak}",
            entry.name
        );
    }
}

/// Every partial of every voice of an eight-note chord, held.
const CHORD: [u8; 8] = [24, 28, 31, 36, 40, 43, 48, 52];

#[test]
#[ignore = "timing, run by hand in release"]
fn voices_speed() {
    let speech = sung(220.0, 6.0, 48_000.0, 10.0);
    let start = Instant::now();
    let map = Arc::new(analyze(48_000.0, &speech, &|_| {}));
    println!(
        "analysis: {:.0} ms for 10 s, {} slots",
        start.elapsed().as_secs_f64() * 1e3,
        map.slots
    );
    let events = CHORD.map(|key| on(key, 0));
    let cost = |name: &str, params: &[(&str, f64)]| {
        let mut filament = test_instance(Some(Arc::clone(&map)), RATE);
        set(&mut filament, "Source", 0.0);
        for &(name, value) in params {
            set(&mut filament, name, value);
        }
        let ns = render_ns_per_frame(filament.processor.as_mut(), frames(5.0), &events, 5);
        println!("{name}: {ns:.0} ns per sample at 8 voices");
    };
    cost("saw, 512 partials", &[]);
    let tools = [
        ("Formant Keep", 1.0),
        ("Shape 3 Gain", -20.0),
        ("Ripple Depth", 0.8),
        ("Harmonic Stretch", -0.3),
        ("Blur", 100.0),
    ];
    cost("saw, every tool on", &tools);
    let mut wide = tools.to_vec();
    wide.push(("Unison", 8.0));
    cost("saw, every tool on, unison 8", &wide);
    cost(
        "choir with noise",
        &[("Source", 3.0), ("Formant Keep", 1.0)],
    );
    cost("file", &[("Source", SOURCE_FILE as f64)]);
}
