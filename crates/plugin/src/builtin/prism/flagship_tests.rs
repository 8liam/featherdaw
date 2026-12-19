//! Render tests for the flagship blocks: oscillator C, macros, LFOs 5 to 8
//! and their extras, matrix rows 9 to 16 and their extras, envelope hold
//! and curves, per-source routing, filter extras and types, warps, voicing
//! and the new effects. Each one checks that the block changes the sound.

use super::config::{DISTORTION_MODE_LABELS, FILTER_TYPE_LABELS, WARP_LABELS};
use super::params::{PARAM_COUNT, SPECS};
use super::tables::draw_cycle;
use super::tests::{assert_pitch, frames, off, on, peak, pitch, prism, render, set, sine};
use crate::Event;

/// Renders `events` over `seconds` on a fresh Prism with `values` set.
fn play(values: &[(&str, f64)], seconds: f64, events: &[Event]) -> [Vec<f32>; 2] {
    let mut synth = prism();
    for &(name, value) in values {
        set(&mut synth, name, value);
    }
    render(&mut synth, frames(seconds), events)
}

/// One held C4 for `seconds`.
fn note(values: &[(&str, f64)], seconds: f64) -> [Vec<f32>; 2] {
    play(values, seconds, &[on(60, 0.0)])
}

/// Largest sample difference between two renders.
fn difference(a: &[Vec<f32>; 2], b: &[Vec<f32>; 2]) -> f32 {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .fold(0.0, |most, (x, y)| most.max((x - y).abs()))
}

fn assert_changes(name: &str, base: &[(&str, f64)], changed: &[(&str, f64)], seconds: f64) {
    let a = note(base, seconds);
    let mut values = base.to_vec();
    values.extend_from_slice(changed);
    let b = note(&values, seconds);
    peak(&b);
    let moved = difference(&a, &b);
    assert!(moved > 1e-3, "{name} changed the output by only {moved}");
}

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

#[test]
fn appended_params_keep_their_ids() {
    assert_eq!(PARAM_COUNT, 370);
    for (id, name) in [
        (142, "B Detune Range (cents)"),
        (143, "C On"),
        (158, "C Random Phase"),
        (160, "C Detune Range (cents)"),
        (161, "Macro 1"),
        (168, "Macro 8"),
        (169, "LFO 5 Shape"),
        (188, "LFO 8 Retrigger"),
        (189, "LFO 1 Mode"),
        (228, "LFO 8 Phase"),
        (229, "Mod 9 Source"),
        (252, "Mod 16 Amount"),
        (253, "Mod 1 Aux Source"),
        (300, "Mod 16 Bipolar"),
        (301, "Amp Hold"),
        (304, "Env 4 Hold"),
        (305, "Amp Attack Curve"),
        (316, "Env 4 Release Curve"),
        (317, "A Route"),
        (321, "Noise Route"),
        (322, "Sub Pan"),
        (325, "Noise Key Track"),
        (326, "F1 Mix"),
        (331, "F2 Fat"),
        (332, "Legato"),
        (335, "Master Tune (cents)"),
        (336, "Hyper On"),
        (341, "Flanger On"),
        (346, "Phaser On"),
        (351, "Compressor On"),
        (356, "Compressor Gain"),
        (357, "EQ On"),
        (362, "FX Filter On"),
        (366, "FX Filter Mix"),
        (367, "Distortion Mode"),
        (368, "Mod Wheel"),
        (369, "Aftertouch"),
    ] {
        assert_eq!(SPECS[id].0, name, "id {id}");
    }
}

#[test]
fn oscillator_c_plays_on_its_own_and_follows_its_tuning() {
    let alone = [
        ("A On", 0.0),
        ("C On", 1.0),
        ("F1 On", 0.0),
        ("Mod 1 Amount", 0.0),
    ];
    let audio = note(&alone, 0.3);
    assert!(peak(&audio) > 0.02, "C is silent");
    assert_eq!(peak(&note(&[("A On", 0.0)], 0.1)), 0.0);
    let mut sine_c = alone.to_vec();
    sine_c.extend([("C Table", 5.0), ("C Position", 0.0), ("C Octave", 1.0)]);
    let audio = play(&sine_c, 0.3, &[on(69, 0.0)]);
    assert_pitch(pitch(&audio[0][frames(0.12)..frames(0.25)]), 880.0);
    assert_changes(
        "C unison",
        &alone,
        &[("C Unison", 7.0), ("C Detune", 0.5)],
        0.2,
    );
}

#[test]
fn macros_drive_the_matrix_and_can_be_modulated() {
    let routed = [
        ("Mod 1 Amount", 0.0),
        ("Mod 2 Source", 19.0),
        ("Mod 2 Destination", 11.0),
        ("Mod 2 Amount", -0.8),
    ];
    assert_changes("Macro 1", &routed, &[("Macro 1", 1.0)], 0.2);
    // Macro 2 moved by the constant source, feeding cutoff through row 3.
    let chained = [
        ("Mod 1 Amount", 0.0),
        ("Mod 2 Source", 20.0),
        ("Mod 2 Destination", 11.0),
        ("Mod 2 Amount", -0.8),
    ];
    assert_changes(
        "a macro destination",
        &chained,
        &[
            ("Mod 3 Source", 28.0),
            ("Mod 3 Destination", 69.0),
            ("Mod 3 Amount", 1.0),
        ],
        0.2,
    );
}

#[test]
fn lfos_five_to_eight_modulate() {
    for (lfo, source) in [(5, 12.0), (6, 13.0), (7, 14.0), (8, 15.0)] {
        let rate = format!("LFO {lfo} Rate");
        assert_changes(
            &format!("LFO {lfo}"),
            &[("Mod 1 Amount", 0.0), (rate.as_str(), 8.0)],
            &[
                ("Mod 2 Source", source),
                ("Mod 2 Destination", 15.0),
                ("Mod 2 Amount", -0.9),
            ],
            0.3,
        );
    }
}

/// LFO 1 at 4 Hz on amplitude.
const TREMOLO: [(&str, f64); 5] = [
    ("Mod 1 Amount", 0.0),
    ("LFO 1 Rate", 4.0),
    ("Mod 2 Source", 4.0),
    ("Mod 2 Destination", 15.0),
    ("Mod 2 Amount", -1.0),
];

#[test]
fn lfo_mode_delay_rise_smooth_and_phase_shape_the_lfo() {
    // A late note: Free keeps the running phase, Trigger restarts it.
    let late = [on(60, 0.3)];
    let mut trigger = TREMOLO.to_vec();
    trigger.push(("LFO 1 Mode", 0.0));
    assert!(difference(&play(&TREMOLO, 0.8, &late), &play(&trigger, 0.8, &late)) > 1e-3);
    assert_changes("phase", &TREMOLO, &[("LFO 1 Phase", 0.5)], 0.6);
    assert_changes("rise", &TREMOLO, &[("LFO 1 Rise", 400.0)], 0.6);
    assert_changes("smooth", &TREMOLO, &[("LFO 1 Smooth", 1.0)], 0.6);
    // A one-shot square stops on its low half, which closes the amp.
    let mut one_shot = TREMOLO.to_vec();
    one_shot.extend([
        ("LFO 1 Shape", 4.0),
        ("LFO 1 Mode", 1.0),
        ("Mod 2 Amount", 1.0),
    ]);
    let audio = note(&one_shot, 1.0);
    assert!(
        rms(&audio[0][frames(0.5)..]) < 1e-3,
        "the one-shot kept cycling: {}",
        rms(&audio[0][frames(0.5)..])
    );
    // During its delay the LFO is still: the start matches no modulation.
    let mut delayed = TREMOLO.to_vec();
    delayed.push(("LFO 1 Delay", 500.0));
    let still = note(&[("Mod 1 Amount", 0.0)], 0.4);
    let waiting = note(&delayed, 0.4);
    let early = frames(0.4);
    let moved = difference(
        &[still[0][..early].to_vec(), still[1][..early].to_vec()],
        &[waiting[0][..early].to_vec(), waiting[1][..early].to_vec()],
    );
    assert!(moved < 1e-6, "the LFO moved during its delay: {moved}");
}

#[test]
fn matrix_rows_nine_to_sixteen_and_row_extras_work() {
    let row16 = [
        ("Mod 1 Amount", 0.0),
        ("Mod 16 Source", 28.0),
        ("Mod 16 Destination", 11.0),
    ];
    assert_changes("row 16", &row16, &[("Mod 16 Amount", -0.8)], 0.2);
    let constant = [
        ("Mod 1 Amount", 0.0),
        ("Mod 9 Source", 28.0),
        ("Mod 9 Destination", 11.0),
        ("Mod 9 Amount", -0.5),
    ];
    // Aux source Key reads 0.0 at C4, so it cancels the row.
    assert_changes("aux source", &constant, &[("Mod 9 Aux Source", 9.0)], 0.2);
    let quarter = [
        ("Mod 1 Amount", 0.0),
        ("Macro 3", 0.25),
        ("Mod 9 Source", 21.0),
        ("Mod 9 Destination", 11.0),
        ("Mod 9 Amount", -0.5),
    ];
    assert_changes("bipolar", &quarter, &[("Mod 9 Bipolar", 1.0)], 0.2);
    let half = [
        ("Mod 1 Amount", 0.0),
        ("Macro 3", 0.5),
        ("Mod 9 Source", 21.0),
        ("Mod 9 Destination", 11.0),
        ("Mod 9 Amount", -0.8),
    ];
    assert_changes("curve", &half, &[("Mod 9 Curve", 1.0)], 0.2);
}

#[test]
fn every_effect_destination_moves_its_effect() {
    let switches = [
        "Distortion On",
        "Distortion On",
        "Chorus On",
        "Delay On",
        "Reverb On",
        "Hyper On",
        "Flanger On",
        "Phaser On",
        "FX Filter On",
        "FX Filter On",
    ];
    for (offset, switch) in switches.iter().enumerate() {
        let dest = (58 + offset) as f64;
        let base = [
            ("Mod 1 Amount", 0.0),
            (*switch, 1.0),
            ("Distortion Mix", 0.2),
            ("Chorus Mix", 0.0),
            ("Delay Mix", 0.0),
            ("Reverb Mix", 0.0),
            ("Hyper Mix", 0.0),
            ("Flanger Mix", 0.0),
            ("Phaser Mix", 0.0),
            ("FX Filter Mix", 0.5),
            ("LFO 1 Rate", 6.0),
            ("Mod 2 Source", 4.0),
            ("Mod 2 Destination", dest),
        ];
        assert_changes(
            &format!("destination {dest}"),
            &base,
            &[("Mod 2 Amount", 0.5)],
            0.4,
        );
    }
}

#[test]
fn performance_sources_follow_their_params() {
    for (name, source) in [("Mod Wheel", 16.0), ("Aftertouch", 17.0)] {
        assert_changes(
            name,
            &[
                ("Mod 1 Amount", 0.0),
                ("Mod 2 Source", source),
                ("Mod 2 Destination", 11.0),
                ("Mod 2 Amount", -0.8),
            ],
            &[(name, 1.0)],
            0.2,
        );
    }
}

#[test]
fn envelope_hold_and_curves_shape_the_level() {
    let pluck = [
        ("Mod 1 Amount", 0.0),
        ("Amp Decay", 50.0),
        ("Amp Sustain", 0.0),
    ];
    let plain = note(&pluck, 0.4);
    let mut held = pluck.to_vec();
    held.push(("Amp Hold", 200.0));
    let held = note(&held, 0.4);
    let window = frames(0.1)..frames(0.2);
    assert!(
        rms(&held[0][window.clone()]) > 10.0 * rms(&plain[0][window]),
        "hold did not keep the level up"
    );
    assert_changes(
        "attack curve",
        &[("Amp Attack", 200.0)],
        &[("Amp Attack Curve", 1.0)],
        0.3,
    );
    assert_changes("decay curve", &pluck, &[("Amp Decay Curve", -1.0)], 0.3);
    // Env 2 on cutoff, its decay bent.
    let filter_env = [
        ("Mod 1 Source", 1.0),
        ("Mod 1 Amount", 0.6),
        ("F1 Cutoff", 300.0),
    ];
    assert_changes(
        "env 2 curve",
        &filter_env,
        &[("Env 2 Decay Curve", 1.0)],
        0.4,
    );
    assert_changes("env 2 hold", &filter_env, &[("Env 2 Hold", 300.0)], 0.4);
    let release = |curve: f64| {
        play(
            &[("Amp Release", 300.0), ("Amp Release Curve", curve)],
            0.5,
            &[on(60, 0.0), off(60, 0.1)],
        )
    };
    assert!(difference(&release(0.0), &release(1.0)) > 1e-3);
}

#[test]
fn routes_send_sources_around_the_filters() {
    let dark = [("Mod 1 Amount", 0.0), ("F1 Cutoff", 200.0)];
    let filtered = note(&dark, 0.2);
    let mut direct = dark.to_vec();
    direct.push(("A Route", 3.0));
    let direct = note(&direct, 0.2);
    assert!(
        peak(&direct) > peak(&filtered) * 1.5,
        "Direct still filtered"
    );
    let two = [
        ("Mod 1 Amount", 0.0),
        ("F1 Cutoff", 200.0),
        ("F2 On", 1.0),
        ("F2 Type", 0.0),
        ("F2 Cutoff", 8_000.0),
    ];
    assert_changes("route to filter 2", &two, &[("A Route", 1.0)], 0.2);
    let mut parallel = two.to_vec();
    parallel.push(("Filter Routing", 1.0));
    assert_changes("parallel route", &parallel, &[("A Route", 0.0)], 0.2);
    assert_changes(
        "sub route",
        &[("A On", 0.0), ("Sub On", 1.0), ("F1 Cutoff", 40.0)],
        &[("Sub Route", 3.0)],
        0.2,
    );
}

#[test]
fn sub_and_noise_pan_pitch_and_key_track() {
    let sub = note(&[("A On", 0.0), ("Sub On", 1.0), ("Sub Pan", -1.0)], 0.2);
    assert!(peak(&[sub[0].clone(), sub[0].clone()]) > 0.01);
    assert!(
        sub[1].iter().all(|sample| sample.abs() < 1e-6),
        "sub panned left leaks right"
    );
    let noise = [("A On", 0.0), ("Noise On", 1.0)];
    assert_changes("noise pan", &noise, &[("Noise Pan", 1.0)], 0.2);
    assert_changes("noise pitch", &noise, &[("Noise Pitch", 0.3)], 0.2);
    let low = [("A On", 0.0), ("Noise On", 1.0), ("Noise Pitch", 0.5)];
    let mut tracked = low.to_vec();
    tracked.push(("Noise Key Track", 1.0));
    let high = [on(84, 0.0)];
    assert!(difference(&play(&low, 0.2, &high), &play(&tracked, 0.2, &high)) > 1e-3);
}

#[test]
fn every_new_filter_type_sounds_different_and_stays_finite() {
    let base = [
        ("Mod 1 Amount", 0.0),
        ("F1 Cutoff", 900.0),
        ("F1 Resonance", 0.6),
    ];
    let low = note(&base, 0.2);
    for (kind, label) in FILTER_TYPE_LABELS.iter().enumerate().skip(5) {
        let mut values = base.to_vec();
        values.push(("F1 Type", kind as f64));
        let audio = note(&values, 0.2);
        let level = peak(&audio);
        assert!((0.001..1.0).contains(&level), "{label}: peak {level}");
        assert!(difference(&low, &audio) > 1e-3, "{label}");
    }
}

#[test]
fn filter_mix_pan_and_fat_work() {
    let dark = [("Mod 1 Amount", 0.0), ("F1 Cutoff", 200.0)];
    assert_changes("filter mix", &dark, &[("F1 Mix", 0.0)], 0.2);
    assert_changes("filter fat", &dark, &[("F1 Fat", 1.0)], 0.2);
    let left = note(&[("Mod 1 Amount", 0.0), ("F1 Pan", -1.0)], 0.2);
    assert!(
        left[1].iter().all(|sample| sample.abs() < 1e-6),
        "filter pan leaks"
    );
    assert!(peak(&left) > 0.01);
    assert_changes(
        "f2 extras",
        &[
            ("Mod 1 Amount", 0.0),
            ("F2 On", 1.0),
            ("F2 Type", 0.0),
            ("F2 Cutoff", 300.0),
        ],
        &[("F2 Mix", 0.3), ("F2 Pan", 0.5), ("F2 Fat", 0.8)],
        0.2,
    );
}

#[test]
fn every_new_warp_mode_changes_the_wave() {
    let base = [("Mod 1 Amount", 0.0), ("B On", 1.0), ("A Warp", 0.7)];
    let off = note(&base, 0.1);
    for (mode, label) in WARP_LABELS.iter().enumerate().skip(6) {
        let mut values = base.to_vec();
        values.push(("A Warp Mode", mode as f64));
        let audio = note(&values, 0.1);
        assert!(difference(&off, &audio) > 1e-3, "{label}");
        let c = [
            ("A On", 0.0),
            ("C On", 1.0),
            ("C Warp", 0.7),
            ("C Warp Mode", mode as f64),
        ];
        assert!(peak(&note(&c, 0.1)) > 0.001, "C {label}");
    }
}

#[test]
fn master_tune_shifts_every_oscillator() {
    let mut synth = prism();
    sine(&mut synth);
    set(&mut synth, "Master Tune (cents)", 100.0);
    let audio = render(&mut synth, frames(0.3), &[on(69, 0.0)]);
    assert_pitch(pitch(&audio[0][frames(0.12)..frames(0.25)]), 466.16);
}

#[test]
fn legato_always_glide_and_glide_curve_change_the_voicing() {
    let mono = [("Voice Mode", 1.0), ("Glide", 200.0), ("Mod 1 Amount", 0.0)];
    let overlap = [on(48, 0.0), on(60, 0.2)];
    // Mono retriggers the envelopes; Legato does not.
    let plucky = [
        ("Voice Mode", 1.0),
        ("Amp Decay", 80.0),
        ("Amp Sustain", 0.2),
        ("Mod 1 Amount", 0.0),
    ];
    let retriggered = play(&plucky, 0.4, &overlap);
    let mut legato = plucky.to_vec();
    legato.push(("Legato", 1.0));
    let legato = play(&legato, 0.4, &overlap);
    let after = frames(0.2)..frames(0.25);
    assert!(rms(&retriggered[0][after.clone()]) > 1.5 * rms(&legato[0][after]));
    // Always Glide slides between notes that do not overlap.
    let apart = [on(48, 0.0), off(48, 0.1), on(60, 0.3)];
    let plain = play(&mono, 0.6, &apart);
    let mut always = mono.to_vec();
    always.push(("Always Glide", 1.0));
    let always = play(&always, 0.6, &apart);
    assert!(difference(&plain, &always) > 1e-3);
    let mut curved = mono.to_vec();
    curved.push(("Glide Curve", 1.0));
    assert!(difference(&play(&mono, 0.5, &overlap), &play(&curved, 0.5, &overlap)) > 1e-3);
}

#[test]
fn every_new_effect_changes_the_sound() {
    let chord = [("Mod 1 Amount", 0.0), ("Amp Release", 50.0)];
    for (switch, extra) in [
        ("Hyper On", ("Hyper Mix", 0.8)),
        ("Flanger On", ("Flanger Mix", 0.6)),
        ("Phaser On", ("Phaser Mix", 0.6)),
        ("Compressor On", ("Compressor Threshold", -40.0)),
        ("EQ On", ("EQ High Gain", -12.0)),
        ("FX Filter On", ("FX Filter Cutoff", 300.0)),
    ] {
        assert_changes(switch, &chord, &[(switch, 1.0), extra], 0.3);
    }
    let dist = [
        ("Mod 1 Amount", 0.0),
        ("Distortion On", 1.0),
        ("Distortion Drive", 24.0),
    ];
    let shape = note(&dist, 0.2);
    for (mode, label) in DISTORTION_MODE_LABELS.iter().enumerate().skip(1) {
        let mut values = dist.to_vec();
        values.push(("Distortion Mode", mode as f64));
        let audio = note(&values, 0.2);
        let level = peak(&audio);
        assert!(level.is_finite() && level < 2.0, "{label}: {level}");
        assert!(difference(&shape, &audio) > 1e-3, "{label}");
    }
}

#[test]
fn lfos_modulate_rates_envelopes_and_effect_mixes() {
    assert_changes(
        "LFO rate",
        &TREMOLO,
        &[
            ("Mod 3 Source", 28.0),
            ("Mod 3 Destination", 38.0),
            ("Mod 3 Amount", 0.5),
        ],
        0.6,
    );
    assert_changes(
        "amp attack",
        &[("Mod 1 Amount", 0.0), ("Amp Attack", 100.0)],
        &[
            ("Mod 2 Source", 28.0),
            ("Mod 2 Destination", 46.0),
            ("Mod 2 Amount", 0.5),
        ],
        0.3,
    );
    assert_changes(
        "reverb mix",
        &[
            ("Mod 1 Amount", 0.0),
            ("Reverb On", 1.0),
            ("Reverb Mix", 0.0),
        ],
        &[
            ("Mod 2 Source", 28.0),
            ("Mod 2 Destination", 62.0),
            ("Mod 2 Amount", 0.8),
        ],
        0.3,
    );
    assert_changes(
        "osc pan and detune",
        &[("Mod 1 Amount", 0.0), ("A Unison", 4.0)],
        &[
            ("Mod 2 Source", 28.0),
            ("Mod 2 Destination", 21.0),
            ("Mod 2 Amount", 0.8),
            ("Mod 3 Source", 28.0),
            ("Mod 3 Destination", 22.0),
            ("Mod 3 Amount", 0.8),
        ],
        0.3,
    );
}

#[test]
fn a_table_cycle_draws_for_the_editor() {
    let mut saw = [0.0_f32; 64];
    draw_cycle(0, 0.66, &mut saw);
    let mut sine = [0.0_f32; 64];
    draw_cycle(5, 0.0, &mut sine);
    assert!(saw.iter().any(|sample| sample.abs() > 0.1));
    assert!(saw.iter().zip(&sine).any(|(a, b)| (a - b).abs() > 0.05));
}
