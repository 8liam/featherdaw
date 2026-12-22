use std::collections::HashSet;
use std::time::Instant;

use realfft::RealFftPlanner;

use super::WAVETABLE_ID;
use super::config::*;
use super::params::{PARAM_COUNT, SPECS};
use super::tables::{frame_samples, top_harmonic};
use crate::builtin::probe::*;
use crate::builtin::set_wavetable;
use crate::layout::{Display, Item};
use crate::preset::{Preset, factory_entries};
use crate::{ParamKind, Registry, TransportInfo};

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&s| f64::from(s).powi(2)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

fn played(transport: TransportInfo) -> TransportInfo {
    TransportInfo {
        playing: true,
        tempo: 120.0,
        ..transport
    }
}

#[test]
fn the_default_patch_is_tuned_and_clean() {
    let mut synth = instance(WAVETABLE_ID);
    let audio = render(
        &mut synth,
        frames(0.5),
        &[on(69, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert!(peak(&audio[0]) > 0.1);
    assert_pitch(pitch(&audio[0][frames(0.1)..], 440.0), 440.0, 5.0);
}

#[test]
fn every_table_sounds_clean_across_its_positions_and_keys() {
    for (table, label) in TABLE_LABELS.iter().enumerate() {
        for position in [0.0, 0.37, 1.0] {
            let mut synth = instance(WAVETABLE_ID);
            set(&mut synth, "Osc 1 Table", table as f64);
            set(&mut synth, "Osc 1 Position", position);
            set(&mut synth, "Osc 1 Unison", 4.0);
            let events = [on(24, 0), on(60, 0), on(108, 0), off(60, frames(0.2))];
            let audio = render(&mut synth, frames(0.3), &events, TransportInfo::default());
            assert_clean(&audio);
            assert!(rms(&audio[0]) > 0.01, "{label} at {position} is silent");
        }
    }
}

#[test]
fn position_morphs_the_frame() {
    let render_at = |position: f64| {
        let mut synth = instance(WAVETABLE_ID);
        set(&mut synth, "Osc 1 Random Phase", 0.0);
        set(&mut synth, "Osc 1 Position", position);
        render(
            &mut synth,
            frames(0.2),
            &[on(57, 0)],
            TransportInfo::default(),
        )
    };
    let (start, end) = (render_at(0.0), render_at(1.0));
    let difference: f64 = start[0]
        .iter()
        .zip(&end[0])
        .map(|(a, b)| f64::from(a - b).abs())
        .sum();
    assert!(difference > 100.0, "{difference}");
}

#[test]
fn every_copy_of_every_frame_stays_within_its_harmonics() {
    let mut planner = RealFftPlanner::<f64>::new();
    for (table, label) in TABLE_LABELS.iter().enumerate() {
        for frame in [0, TABLE_FRAMES / 2, TABLE_FRAMES - 1] {
            for level in 0..MIP_LEVELS {
                let samples = frame_samples(table, frame, level);
                // Each frame is normalized on its widest copy; dropping harmonics
                // can raise a narrower copy's peak a little.
                assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.5));
                let fft = planner.plan_fft_forward(samples.len());
                let mut input: Vec<f64> = samples.iter().map(|&s| f64::from(s)).collect();
                let mut output = fft.make_output_vec();
                fft.process(&mut input, &mut output).expect("fft");
                let above: f64 = output[top_harmonic(level) + 1..]
                    .iter()
                    .map(|bin| bin.norm_sqr())
                    .sum();
                let total: f64 = output.iter().map(|bin| bin.norm_sqr()).sum();
                assert!(above <= total * 1e-9, "{label} frame {frame} copy {level}");
            }
        }
    }
}

/// Share of the energy that lies away from the harmonics of `fundamental`.
fn alias_ratio(samples: &[f32], fundamental: f64) -> f64 {
    let len = samples.len();
    let mut planner = RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(len);
    let mut input: Vec<f64> = samples
        .iter()
        .enumerate()
        .map(|(index, &sample)| {
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * index as f64 / len as f64).cos();
            f64::from(sample) * hann
        })
        .collect();
    let mut output = fft.make_output_vec();
    fft.process(&mut input, &mut output).expect("fft");
    let bin_hz = f64::from(RATE) / len as f64;
    // Hann leakage spans a few bins either side of each harmonic.
    let guard = 6.0 * bin_hz;
    let (mut harmonic, mut alias) = (0.0, 0.0);
    for (bin, value) in output.iter().enumerate().skip(1) {
        let freq = bin as f64 * bin_hz;
        let nearest = (freq / fundamental).round() * fundamental;
        let energy = value.norm_sqr();
        if nearest > 0.0 && (freq - nearest).abs() <= guard {
            harmonic += energy;
        } else {
            alias += energy;
        }
    }
    alias / (harmonic + alias)
}

#[test]
fn a_bright_saw_at_c8_does_not_alias() {
    // C8, MIDI key 108.
    let fundamental = 440.0 * 2f64.powf((108.0 - 69.0) / 12.0);
    for (table, position) in [(1, 0.0), (6, 1.0), (2, 1.0)] {
        let mut synth = instance(WAVETABLE_ID);
        set(&mut synth, "Osc 1 Table", table as f64);
        set(&mut synth, "Osc 1 Position", position);
        set(&mut synth, "Filter Cutoff", 20_000.0);
        set(&mut synth, "Filter Resonance", 0.0);
        // Quiet, so the output saturator stays linear.
        set(&mut synth, "Level", 0.02);
        let audio = render(
            &mut synth,
            frames(0.6),
            &[on(108, 0)],
            TransportInfo::default(),
        );
        let window = &audio[0][frames(0.2)..frames(0.2) + 16_384];
        let ratio = alias_ratio(window, fundamental);
        println!(
            "{} at C8: {:.1} dB off-harmonic",
            TABLE_LABELS[table],
            10.0 * ratio.log10()
        );
        assert!(
            ratio < 1e-3,
            "{} aliases: {:.1} dB",
            TABLE_LABELS[table],
            10.0 * ratio.log10()
        );
    }
}

/// Off-harmonic energy, in dB, of one unfiltered oscillator at `key`.
fn alias_db(key: u8, settings: &[(&str, f64)]) -> f64 {
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "Filter Cutoff", 20_000.0);
    set(&mut synth, "Filter Resonance", 0.0);
    // Quiet, so the output saturator stays linear.
    set(&mut synth, "Level", 0.02);
    for &(name, value) in settings {
        set(&mut synth, name, value);
    }
    let audio = render(
        &mut synth,
        frames(1.0),
        &[on(key, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    let fundamental = 440.0 * ((f64::from(key) - 69.0) / 12.0).exp2();
    let window = &audio[0][frames(0.2)..frames(0.2) + 32_768];
    10.0 * alias_ratio(window, fundamental).log10()
}

#[test]
fn warps_keep_aliases_down() {
    for key in [48, 72, 84, 96, 108] {
        for (mode, label) in WARP_MODES.iter().enumerate().skip(1) {
            // Most off-harmonic energy, in dB. Only the bends still cut
            // corners at the working rate.
            let limit = match mode {
                WARP_BEND_UP | WARP_BEND_DOWN => -44.0,
                _ => -50.0,
            };
            for (table, position) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (7.0, 0.5)] {
                for warp in [0.3, 1.0] {
                    let db = alias_db(
                        key,
                        &[
                            ("Osc 1 Table", table),
                            ("Osc 1 Position", position),
                            ("Osc 1 Warp Mode", mode as f64),
                            ("Osc 1 Warp", warp),
                            // A silent sine for the FM mode to read.
                            ("Osc 2 On", 1.0),
                            ("Osc 2 Level", 0.0),
                            ("Osc 2 Table", 0.0),
                        ],
                    );
                    assert!(
                        db < limit,
                        "{label} {warp} of table {table} at {position}, key {key}: {db:.1} dB"
                    );
                }
            }
        }
    }
}

#[test]
fn fm_from_a_bright_oscillator_keeps_aliases_down() {
    for key in [48, 72, 96, 108] {
        for (table, position) in [(1.0, 0.0), (1.0, 1.0), (2.0, 1.0), (6.0, 1.0), (7.0, 1.0)] {
            for warp in [0.3, 1.0] {
                let db = alias_db(
                    key,
                    &[
                        ("Osc 1 Table", 1.0),
                        ("Osc 1 Warp Mode", WARP_FM as f64),
                        ("Osc 1 Warp", warp),
                        ("Osc 2 On", 1.0),
                        ("Osc 2 Level", 0.0),
                        ("Osc 2 Table", table),
                        ("Osc 2 Position", position),
                    ],
                );
                assert!(
                    db < -50.0,
                    "FM {warp} from table {table} at {position}, key {key}: {db:.1} dB"
                );
            }
        }
    }
}

#[test]
fn oscillators_that_fm_each_other_stay_on_pitch() {
    for key in [48, 72, 84, 96, 108] {
        for (table, position) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0), (7.0, 0.5)] {
            for (warp, back) in [(0.3, 0.3), (0.3, 1.0), (1.0, 1.0)] {
                let db = alias_db(key, &cross_fm(table, position, warp, back));
                assert!(
                    db < -50.0,
                    "FM {warp} and {back} of table {table} at {position}, key {key}: {db:.1} dB"
                );
            }
        }
    }
}

/// Prints the most off-harmonic energy of Sync, and of both oscillators FM
/// warping each other, over tables and amounts.
///
/// `cargo test -p studio-plugin --release wavetable_alias_report -- --ignored --nocapture`
#[test]
#[ignore = "report, run in release"]
fn wavetable_alias_report() {
    const TABLES: [(f64, f64); 7] = [
        (0.0, 0.0),
        (1.0, 0.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (5.0, 1.0),
        (6.0, 1.0),
        (7.0, 0.5),
    ];
    const AMOUNTS: [f64; 7] = [0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0];
    for key in [48, 72, 84, 96, 108] {
        for (table, position) in TABLES {
            let dbs = AMOUNTS.map(|warp| alias_db(key, &sync(table, position, warp)));
            println!("sync key {key} table {table} at {position}: {dbs:6.1?}");
        }
        for (table, position) in TABLES {
            let dbs = AMOUNTS.map(|warp| alias_db(key, &cross_fm(table, position, warp, warp)));
            println!("cross key {key} table {table} at {position}: {dbs:6.1?}");
        }
    }
}

fn sync(table: f64, position: f64, warp: f64) -> [(&'static str, f64); 4] {
    [
        ("Osc 1 Table", table),
        ("Osc 1 Position", position),
        ("Osc 1 Warp Mode", WARP_SYNC as f64),
        ("Osc 1 Warp", warp),
    ]
}

/// Both oscillators FM warping each other.
fn cross_fm(table: f64, position: f64, warp: f64, back: f64) -> [(&'static str, f64); 10] {
    [
        ("Osc 1 Table", table),
        ("Osc 1 Position", position),
        ("Osc 1 Warp Mode", WARP_FM as f64),
        ("Osc 1 Warp", warp),
        ("Osc 2 On", 1.0),
        ("Osc 2 Level", 0.5),
        ("Osc 2 Table", table),
        ("Osc 2 Position", position),
        ("Osc 2 Warp Mode", WARP_FM as f64),
        ("Osc 2 Warp", back),
    ]
}

/// Renders the default patch with `settings` on one A3.
fn a3(settings: &[(&str, f64)]) -> [Vec<f32>; 2] {
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "Osc 1 Random Phase", 0.0);
    set(&mut synth, "Osc 2 Random Phase", 0.0);
    for &(name, value) in settings {
        set(&mut synth, name, value);
    }
    let audio = render(
        &mut synth,
        frames(0.5),
        &[on(57, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    audio
}

#[test]
fn every_warp_changes_the_cycle_and_keeps_its_pitch_without_dc() {
    let silent_osc_2 = [("Osc 2 On", 1.0), ("Osc 2 Level", 0.0)];
    let plain = a3(&silent_osc_2);
    for (mode, label) in WARP_MODES.iter().enumerate().skip(1) {
        let settings = [
            silent_osc_2[0],
            silent_osc_2[1],
            ("Osc 1 Warp Mode", mode as f64),
            ("Osc 1 Warp", 0.6),
        ];
        let audio = a3(&settings);
        assert!(
            difference_db(&plain, &audio) > -40.0,
            "{label} does nothing"
        );
        let steady = &audio[0][frames(0.25)..];
        assert_pitch(pitch(steady, 220.0), 220.0, 8.0);
        // Whole cycles of A3: 24 000 frames hold 110.
        let dc = steady.iter().map(|&s| f64::from(s)).sum::<f64>() / steady.len() as f64;
        assert!(dc.abs() < 0.01, "{label} leaves {dc:.4} DC");
        // At 0 only the DC filter is left, which turns A3 by a degree.
        let off = a3(&[silent_osc_2[0], silent_osc_2[1], settings[2]]);
        if matches!(mode, WARP_SYNC | WARP_FM) {
            // The oversampling delays the oscillators by a third of a millisecond.
            let level = 20.0 * (rms(&off[0]) / rms(&plain[0])).log10();
            assert!(level.abs() < 0.1, "{label} at 0 moves the level {level} dB");
        } else {
            assert!(difference_db(&plain, &off) < -42.0, "{label} at 0");
        }
    }
}

#[test]
fn a_silent_oscillator_drives_fm_only_while_it_is_on() {
    let fm = [
        ("Osc 1 Warp Mode", WARP_FM as f64),
        ("Osc 1 Warp", 0.5),
        ("Osc 2 Level", 0.0),
    ];
    let quiet = a3(&fm);
    let driven = a3(&[fm[0], fm[1], fm[2], ("Osc 2 On", 1.0)]);
    let plain = a3(&[]);
    assert_eq!(plain, quiet);
    assert!(difference_db(&plain, &driven) > -40.0);
}

#[test]
fn blend_fades_the_outer_unison_copies() {
    let spread = |blend: f64| {
        let audio = a3(&[
            ("Osc 1 Unison", 7.0),
            ("Osc 1 Detune (cents)", 60.0),
            ("Osc 1 Spread", 1.0),
            ("Osc 1 Blend", blend),
        ]);
        let side: Vec<f32> = audio[0].iter().zip(&audio[1]).map(|(l, r)| l - r).collect();
        rms(&side[frames(0.1)..]) / rms(&audio[0][frames(0.1)..])
    };
    // Only the centred middle copy is left at 0.
    assert!(spread(0.0) < 1e-6);
    assert!(spread(1.0) > 0.1);
}

#[test]
fn the_second_filter_works_in_series_and_in_parallel() {
    let level = |settings: &[(&str, f64)]| rms(&a3(settings)[0][frames(0.1)..]);
    let saw = ("Osc 1 Table", 1.0);
    let (low, high) = (("Filter Cutoff", 200.0), ("Filter 2 Mode", 1.0));
    let high_cutoff = ("Filter 2 Cutoff", 4_000.0);
    let one = level(&[saw, low]);
    let on = ("Filter 2 On", 1.0);
    let series = level(&[saw, low, high, high_cutoff, on]);
    let parallel = level(&[saw, low, high, high_cutoff, on, ("Filter Routing", 1.0)]);
    // A high pass far above a low pass leaves almost nothing in series; side
    // by side the low pass is still heard.
    assert!(series < one * 0.05, "{series} {one}");
    assert!(parallel > one * 0.3, "{parallel} {one}");
}

#[test]
fn env_3_reaches_the_matrix() {
    // Env 3 falls to nothing and opens the amp only while it is up.
    let audio = a3(&[
        ("Env 3 Attack", 1.0),
        ("Env 3 Decay", 100.0),
        ("Env 3 Sustain", 0.0),
        ("Osc 1 Level", 0.001),
        ("Mod 1 Source", SOURCE_ENV_3 as f64),
        ("Mod 1 Destination", DEST_OSC_LEVEL[0] as f64),
        ("Mod 1 Amount", 1.0),
    ]);
    let start = rms(&audio[0][..frames(0.05)]);
    let end = rms(&audio[0][frames(0.2)..]);
    assert!(start > 0.05 && end < start * 0.02, "{start} {end}");
}

#[test]
fn a_full_synth_steals_the_released_then_the_oldest_voice() {
    // Each key's level by correlation with its own sine and cosine.
    let level = |samples: &[f32], key: u8| {
        let step = 440.0 * ((f64::from(key) - 69.0) / 12.0).exp2() / f64::from(RATE);
        let (sin, cos) =
            samples
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(sin, cos), (index, &sample)| {
                    let angle = std::f64::consts::TAU * step * index as f64;
                    let sample = f64::from(sample);
                    (sin + sample * angle.sin(), cos + sample * angle.cos())
                });
        2.0 * sin.hypot(cos) / samples.len() as f64
    };
    let heard = |events: &[crate::Event]| {
        let mut synth = instance(WAVETABLE_ID);
        set(&mut synth, "Polyphony", 3.0);
        set(&mut synth, "Amp Release", 5_000.0);
        set(&mut synth, "Level", 0.2);
        let audio = render(&mut synth, frames(1.0), events, TransportInfo::default());
        assert_clean(&audio);
        [48, 55, 64, 71].map(|key| level(&audio[0][frames(0.5)..], key) > 0.01)
    };
    let keys = [on(48, 0), on(55, 10), on(64, 20)];
    let late = on(71, frames(0.2));
    assert_eq!(heard(&keys), [true, true, true, false]);
    // Nothing released: the oldest goes.
    let mut events = keys.to_vec();
    events.push(late);
    assert_eq!(heard(&events), [false, true, true, true]);
    // A releasing voice goes before an older held one.
    let mut events = keys.to_vec();
    events.extend([off(55, frames(0.1)), late]);
    assert_eq!(heard(&events), [true, false, true, true]);
}

#[test]
fn each_channel_bends_its_own_notes_and_channel_one_bends_them_all() {
    let bent = |note_channel: u8, bend_channel: u8| {
        let mut synth = instance(WAVETABLE_ID);
        let events = [
            crate::Event {
                offset: 0,
                kind: crate::EventKind::PitchBend {
                    channel: bend_channel,
                    value: 1.0,
                },
            },
            crate::Event {
                offset: 0,
                kind: crate::EventKind::NoteOn(crate::NoteEvent {
                    channel: note_channel,
                    ..note(57)
                }),
            },
        ];
        let audio = render(&mut synth, frames(0.4), &events, TransportInfo::default());
        pitch(&audio[0][frames(0.1)..], 230.0)
    };
    let up = 220.0 * (crate::config::PITCH_BEND_RANGE_SEMITONES / 12.0).exp2();
    assert_pitch(bent(0, 0), up, 5.0);
    assert_pitch(bent(3, 0), up, 5.0);
    assert_pitch(bent(3, 3), up, 5.0);
    assert_pitch(bent(3, 4), 220.0, 5.0);
    assert_pitch(bent(0, 3), 220.0, 5.0);
}

/// Writes `samples` as a mono 32-bit float WAV.
fn write_wav(path: &std::path::Path, samples: &[f32]) {
    let data = samples.len() as u32 * 4;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + data).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // Format 3 is float; one channel.
    file.extend(3_u16.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend(4_u16.to_le_bytes());
    file.extend(32_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(data.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    std::fs::write(path, file).expect("write wav");
}

#[test]
fn an_imported_file_plays_its_frames_and_survives_saving() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Two Octaves.wav");
    // Frame one is the second harmonic, frame two the fourth.
    let samples: Vec<f32> = [2.0, 4.0]
        .iter()
        .flat_map(|harmonic| {
            (0..FRAME_SIZE).map(move |n| {
                let phase = harmonic * n as f64 / FRAME_SIZE as f64;
                (phase * std::f64::consts::TAU).sin() as f32
            })
        })
        .collect();
    write_wav(&path, &samples);
    let registry = Registry::with_builtins();
    let mut config = crate::ProcessorConfig::new(crate::ProcessorId::new(WAVETABLE_ID));
    let file = path.to_string_lossy().into_owned();
    set_wavetable(WAVETABLE_ID, &mut config.state, Some(0), Some(file)).expect("sets");
    let setup = crate::ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    for (position, expected) in [(0.0, 440.0), (1.0, 880.0)] {
        let mut synth = registry.instantiate(&config, &setup).expect("builds");
        set(&mut synth, "Osc 1 Position", position);
        let audio = render(
            &mut synth,
            frames(0.3),
            &[on(57, 0)],
            TransportInfo::default(),
        );
        assert_clean(&audio);
        assert_pitch(pitch(&audio[0][frames(0.1)..], expected), expected, 5.0);
    }
    let mut synth = registry.instantiate(&config, &setup).expect("builds");
    assert_eq!(
        synth.controller.save_blob(),
        Some(config.state.blob.clone())
    );
    let drawn = synth.controller.imported_frames(0).expect("frames to draw");
    assert_eq!(drawn.len(), 2);
    assert!(synth.controller.imported_frames(1).is_none());

    // Without its file the oscillator falls back to its built-in table.
    std::fs::remove_file(&path).expect("removes");
    let mut synth = registry.instantiate(&config, &setup).expect("builds");
    let audio = render(
        &mut synth,
        frames(0.3),
        &[on(57, 0)],
        TransportInfo::default(),
    );
    assert_pitch(pitch(&audio[0][frames(0.1)..], 220.0), 220.0, 5.0);
}

#[test]
fn long_tails_never_leave_denormals() {
    let mut synth = instance(WAVETABLE_ID);
    for (name, value) in [
        ("Osc 1 Table", 6.0),
        ("Osc 1 Unison", 8.0),
        ("Osc 1 Warp Mode", WARP_SYNC as f64),
        ("Osc 1 Warp", 0.7),
        ("Osc 2 On", 1.0),
        ("Osc 2 Warp Mode", WARP_FM as f64),
        ("Osc 2 Warp", 0.8),
        ("Sub Level", 1.0),
        ("Noise Level", 1.0),
        ("Filter Slope", 1.0),
        ("Filter Resonance", 1.0),
        ("Filter 2 On", 1.0),
        ("Filter 2 Mode", 1.0),
        ("Filter 2 Slope", 1.0),
        ("Filter 2 Resonance", 1.0),
        ("Amp Release", 2_000.0),
    ] {
        set(&mut synth, name, value);
    }
    let events = [on(36, 0), on(96, 0), off(36, 2_000), off(96, 2_000)];
    let audio = render(&mut synth, frames(3.0), &events, TransportInfo::default());
    assert_clean(&audio);
    assert_eq!(peak(&audio[0][frames(2.5)..]), 0.0);
}

#[test]
fn extreme_settings_stay_finite_and_release_to_silence() {
    for high in [false, true] {
        let mut synth = instance(WAVETABLE_ID);
        set_all(&mut synth, high);
        set(&mut synth, "Amp Release", 50.0);
        set(&mut synth, "Amp Attack", 1.0);
        let events = [
            on(127, 0),
            on(0, 0),
            on(60, 10),
            on(64, 20),
            off(127, frames(0.3)),
            off(0, frames(0.3)),
            off(60, frames(0.3)),
            off(64, frames(0.3)),
        ];
        let audio = render(
            &mut synth,
            frames(1.5),
            &events,
            played(TransportInfo::default()),
        );
        assert_clean(&audio);
        assert_eq!(peak(&audio[0][frames(1.2)..]), 0.0, "tail with high={high}");
    }
}

#[test]
fn hostile_values_are_clamped() {
    let mut synth = instance(WAVETABLE_ID);
    for param in synth.controller.params().to_vec() {
        for value in [f64::NAN, f64::INFINITY, -1e12, 1e12] {
            synth.processor.set_param(param.id, value);
        }
    }
    let audio = render(
        &mut synth,
        frames(0.3),
        &[on(60, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
}

#[test]
fn parameters_have_sane_ranges_and_unique_names() {
    let synth = instance(WAVETABLE_ID);
    let params = synth.controller.params();
    assert_eq!(params.len(), PARAM_COUNT);
    let mut names = HashSet::new();
    for (index, param) in params.iter().enumerate() {
        assert_eq!(param.id.0 as usize, index);
        assert!(names.insert(param.name.to_string()), "{}", param.name);
        assert!(param.min < param.max, "{}", param.name);
        assert!(
            (param.min..=param.max).contains(&param.default),
            "{}",
            param.name
        );
        if let ParamKind::Choice { labels } = &param.kind {
            assert_eq!(labels.len() as f64, param.max + 1.0, "{}", param.name);
        }
    }
    assert_eq!(SPECS.len(), PARAM_COUNT);
    for name in [
        "Osc 2 Position",
        "Osc 1 Unison",
        "Osc 2 Detune (cents)",
        "Osc 1 Spread",
        "Sub Level",
        "Noise Level",
        "Filter Mode",
        "Filter Slope",
        "Filter Drive",
        "Env 2 Release",
        "LFO 2 Sync",
        "Mod 8 Amount",
        "Voice Mode",
        "Glide",
        "Osc 2 Warp Mode",
        "Osc 1 Blend",
        "Osc 1 Imported",
        "Filter 2 Cutoff",
        "Filter Routing",
        "Env 3 Attack",
    ] {
        assert!(names.contains(name), "{name}");
    }
}

#[test]
fn legato_glides_to_the_new_key_without_a_second_voice() {
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "Voice Mode", 2.0);
    set(&mut synth, "Glide", 100.0);
    set(&mut synth, "Osc 1 Table", 0.0);
    let events = [on(57, 0), on(69, frames(0.2))];
    let audio = render(&mut synth, frames(0.8), &events, TransportInfo::default());
    assert_clean(&audio);
    assert_pitch(
        pitch(&audio[0][frames(0.05)..frames(0.19)], 220.0),
        220.0,
        8.0,
    );
    assert_pitch(pitch(&audio[0][frames(0.45)..], 440.0), 440.0, 8.0);
}

#[test]
fn mono_mode_returns_to_the_held_key() {
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "Voice Mode", 1.0);
    let events = [on(57, 0), on(69, frames(0.2)), off(69, frames(0.4))];
    let audio = render(&mut synth, frames(0.8), &events, TransportInfo::default());
    assert_pitch(
        pitch(&audio[0][frames(0.25)..frames(0.39)], 440.0),
        440.0,
        8.0,
    );
    assert_pitch(pitch(&audio[0][frames(0.5)..], 220.0), 220.0, 8.0);
}

#[test]
fn a_synced_square_lfo_gates_the_amp_on_the_beat() {
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "LFO 1 Shape", 3.0);
    // 1/8 at 120 BPM: a quarter-second cycle.
    set(&mut synth, "LFO 1 Sync", 6.0);
    set(&mut synth, "Mod 1 Source", 3.0);
    set(&mut synth, "Mod 1 Destination", 15.0);
    set(&mut synth, "Mod 1 Amount", 1.0);
    let audio = render(
        &mut synth,
        frames(1.0),
        &[on(60, 0)],
        played(TransportInfo::default()),
    );
    assert_clean(&audio);
    let cycle = frames(0.25);
    let half = cycle / 2;
    for start in [cycle, 2 * cycle] {
        let open = rms(&audio[0][start + 200..start + half - 200]);
        let shut = rms(&audio[0][start + half + 200..start + cycle - 200]);
        assert!(open > 0.05 && shut < open * 0.01, "{open} {shut}");
    }
}

#[test]
fn the_filter_modes_and_slopes_shape_the_tone() {
    let level = |mode: f64, slope: f64| {
        let mut synth = instance(WAVETABLE_ID);
        set(&mut synth, "Osc 1 Table", 1.0);
        set(&mut synth, "Filter Mode", mode);
        set(&mut synth, "Filter Slope", slope);
        set(&mut synth, "Filter Cutoff", 300.0);
        let audio = render(
            &mut synth,
            frames(0.3),
            &[on(45, 0)],
            TransportInfo::default(),
        );
        assert_clean(&audio);
        rms(&audio[0][frames(0.1)..])
    };
    let (low, low_24, high) = (level(0.0, 0.0), level(0.0, 1.0), level(1.0, 0.0));
    assert!(low > 0.01 && high > 0.01 && low_24 > 0.01);
    assert!(low_24 < low, "{low_24} {low}");
}

#[test]
fn factory_presets_survive_save_and_load() {
    let registry = Registry::with_builtins();
    let entries: Vec<_> = factory_entries()
        .filter(|entry| entry.processor == WAVETABLE_ID)
        .collect();
    assert!(entries.len() >= 18, "{}", entries.len());
    for entry in entries {
        let preset = entry.build(&registry).expect("builds");
        let text = preset.to_json().expect("serializes");
        let back = Preset::from_json(&text).expect("parses");
        assert_eq!(back, preset, "{}", entry.name);
        let mut first = registry
            .instantiate(
                &preset.config,
                &crate::ProcessSetup {
                    sample_rate: RATE,
                    max_block_frames: BLOCK,
                },
            )
            .expect("instantiates");
        let mut second = registry
            .instantiate(
                &back.config,
                &crate::ProcessSetup {
                    sample_rate: RATE,
                    max_block_frames: BLOCK,
                },
            )
            .expect("instantiates");
        let events = [
            on(48, 0),
            on(55, 0),
            off(48, frames(0.5)),
            off(55, frames(0.5)),
        ];
        let a = render(
            &mut first,
            frames(0.8),
            &events,
            played(TransportInfo::default()),
        );
        let b = render(
            &mut second,
            frames(0.8),
            &events,
            played(TransportInfo::default()),
        );
        assert_clean(&a);
        assert_eq!(a, b, "{}", entry.name);
        assert!(peak(&a[0]) > 0.01, "{} is silent", entry.name);
    }
}

#[test]
fn the_editor_draws_frames_shapes_and_the_response() {
    let synth = instance(WAVETABLE_ID);
    let params = synth.controller.params().to_vec();
    let value = |id: crate::ParamId| {
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let layout = crate::builtin::editor_layout(WAVETABLE_ID, &params);
    let curves: Vec<_> = layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(Display::Curve(draw)) => Some(draw(&value)),
            _ => None,
        })
        .collect();
    // Two filters and two LFOs.
    assert_eq!(curves.len(), 4);
    for points in &curves {
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    let stacks: Vec<_> = layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(Display::Frames { draw, .. }) => Some(draw(&value, None)),
            _ => None,
        })
        .collect();
    assert_eq!(stacks.len(), OSCILLATORS);
    assert_eq!(stacks[0].frames.len(), TABLE_FRAMES);
    // The default frame is an unwarped sine, the first of its stack.
    assert_eq!(stacks[0].position, 0.0);
    let (low, high) = stacks[0]
        .current
        .iter()
        .fold((0.0_f32, 0.0_f32), |(low, high), &sample| {
            (low.min(sample), high.max(sample))
        });
    assert!(low < -0.95 && high > 0.95, "{low} {high}");
}

/// `cargo test -p studio-plugin --release wavetable_cpu -- --ignored --nocapture`
#[test]
#[ignore = "timing, run in release"]
fn wavetable_cpu_for_a_16_voice_chord() {
    let seconds = 10.0;
    for (label, unison, second) in [("1 osc, unison 1", 1.0, 0.0), ("2 osc, unison 4", 4.0, 1.0)] {
        let mut synth = instance(WAVETABLE_ID);
        set(&mut synth, "Polyphony", 16.0);
        set(&mut synth, "Osc 1 Unison", unison);
        set(&mut synth, "Osc 2 On", second);
        set(&mut synth, "Osc 2 Unison", unison);
        set(&mut synth, "Filter Slope", 1.0);
        set(&mut synth, "Filter Drive", 0.3);
        set(&mut synth, "Sub Level", 0.3);
        set(&mut synth, "Mod 1 Source", 3.0);
        set(&mut synth, "Mod 1 Destination", 1.0);
        set(&mut synth, "Mod 1 Amount", 0.5);
        let events: Vec<_> = (0..16).map(|voice| on(36 + voice * 3, 0)).collect();
        let started = Instant::now();
        let audio = render(
            &mut synth,
            frames(seconds),
            &events,
            TransportInfo::default(),
        );
        let elapsed = started.elapsed().as_secs_f64();
        assert_clean(&audio);
        println!(
            "wavetable {label}: 16 voices, {seconds} s rendered in {:.3} s ({:.1}% of real time)",
            elapsed,
            elapsed / seconds * 100.0
        );
    }
}

/// `cargo test -p studio-plugin --release wavetable_ns -- --ignored --nocapture`
#[test]
#[ignore = "timing, run in release"]
fn wavetable_ns_per_sample_at_8_voices_of_8_unison() {
    let events: Vec<_> = (0..8).map(|voice| on(36 + voice * 5, 0)).collect();
    let mut synth = instance(WAVETABLE_ID);
    set(&mut synth, "Osc 1 Table", 1.0);
    set(&mut synth, "Osc 1 Unison", 8.0);
    set(&mut synth, "Osc 1 Position", 0.3);
    let ns = render_ns_per_frame(synth.processor.as_mut(), frames(2.0), &events, 9);
    println!("wavetable 1 osc: 8 voices x 8 unison, {ns:.0} ns/sample");
    set(&mut synth, "Osc 2 On", 1.0);
    set(&mut synth, "Osc 2 Unison", 8.0);
    let ns = render_ns_per_frame(synth.processor.as_mut(), frames(2.0), &events, 9);
    println!("wavetable 2 osc: 8 voices x 8 unison, {ns:.0} ns/sample");
    set(&mut synth, "Filter 2 On", 1.0);
    for (mode, label) in WARP_MODES.iter().enumerate().skip(1) {
        for osc in 1..=OSCILLATORS {
            set(&mut synth, &format!("Osc {osc} Warp Mode"), mode as f64);
            set(&mut synth, &format!("Osc {osc} Warp"), 0.5);
        }
        let ns = render_ns_per_frame(synth.processor.as_mut(), frames(2.0), &events, 9);
        println!("wavetable 2 osc, 2 filters, {label}: 8 voices x 8 unison, {ns:.0} ns/sample");
    }
}
