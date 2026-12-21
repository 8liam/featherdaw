use std::collections::HashSet;
use std::time::Instant;

use realfft::RealFftPlanner;

use super::WAVETABLE_ID;
use super::config::*;
use super::params::{PARAM_COUNT, SPECS};
use super::tables::{frame_samples, top_harmonic};
use crate::builtin::probe::*;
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
    assert!(entries.len() >= 12, "{}", entries.len());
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
    // Two frames, the filter and two LFOs.
    assert_eq!(curves.len(), 5);
    for points in &curves {
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    // The default frame is a sine, so it spans the box.
    let (low, high) = curves[0]
        .iter()
        .fold((1.0_f32, 0.0_f32), |(low, high), [_, y]| {
            (low.min(*y), high.max(*y))
        });
    assert!(low < 0.05 && high > 0.95, "{low} {high}");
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
