use std::f64::consts::TAU;

use super::XENOLOGY_ID;
use super::config::{FILTER_LABELS, FX_LABELS, STRUCTURE_LABELS, WAVE_LABELS};
use crate::builtin::instrument::hz;
use crate::builtin::probe::*;
use crate::layout::{Display, Item};
use crate::param::ParamId;
use crate::{Event, EventKind, NoteEvent, ProcessorInstance, TransportInfo};

/// Harmonics compared between timbres.
const HARMONICS: usize = 16;
/// Smallest timbre distance (L1 between normalized harmonic profiles) that
/// counts as a different sound.
const DISTINCT: f64 = 0.05;
/// Smallest RMS difference between two renders that counts as different.
const DIFFERENT: f64 = 0.01;

/// One plain partial: the given wave, no filter, no drift.
fn plain(wave: f64) -> ProcessorInstance {
    let mut xen = instance(XENOLOGY_ID);
    set(&mut xen, "Analog Feel", 0.0);
    set(&mut xen, "P1 Wave", wave);
    set(&mut xen, "P1 Filter Type", 0.0);
    set(&mut xen, "P1 Amp Sustain", 1.0);
    xen
}

fn play(xen: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> [Vec<f32>; 2] {
    play_at(xen, seconds, events, TransportInfo::default())
}

fn play_at(
    xen: &mut ProcessorInstance,
    seconds: f64,
    events: &[Event],
    transport: TransportInfo,
) -> [Vec<f32>; 2] {
    let audio = render(xen, frames(seconds), events, transport);
    assert_clean(&audio);
    audio
}

fn soft(key: u8, velocity: f32, frame: usize) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOn(NoteEvent {
            velocity,
            ..note(key)
        }),
    }
}

fn window(samples: &[f32], from: f64, to: f64) -> &[f32] {
    &samples[frames(from)..frames(to)]
}

/// Magnitudes of the first harmonics of `f0`, normalized to sum to 1.
fn profile(samples: &[f32], f0: f64) -> [f64; HARMONICS] {
    let rate = f64::from(RATE);
    let mut magnitudes = [0.0; HARMONICS];
    for (index, magnitude) in magnitudes.iter_mut().enumerate() {
        let w = TAU * f0 * (index + 1) as f64 / rate;
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &sample) in samples.iter().enumerate() {
            // Hann window, so the harmonic bins do not leak into each other.
            let hann = 0.5 - 0.5 * (TAU * n as f64 / samples.len() as f64).cos();
            let x = f64::from(sample) * hann;
            re += x * (w * n as f64).cos();
            im -= x * (w * n as f64).sin();
        }
        *magnitude = re.hypot(im);
    }
    let total: f64 = magnitudes.iter().sum::<f64>().max(1e-12);
    magnitudes.map(|magnitude| magnitude / total)
}

fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum()
}

fn rms_difference(a: &[f32], b: &[f32]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(a, b)| f64::from(a - b).powi(2)).sum();
    (sum / a.len() as f64).sqrt()
}

/// Asserts every pair of `sounds` is told apart by `differ`.
fn assert_all_distinct<T>(labels: &[&str], sounds: &[T], differ: impl Fn(&T, &T) -> bool) {
    for (a, first) in sounds.iter().enumerate() {
        for (b, second) in sounds.iter().enumerate().skip(a + 1) {
            assert!(
                differ(first, second),
                "{} and {} sound the same",
                labels[a],
                labels[b]
            );
        }
    }
}

#[test]
fn every_wave_sounds_and_every_pair_differs() {
    let f0 = hz(57.0);
    let profiles: Vec<[f64; HARMONICS]> = (0..WAVE_LABELS.len())
        .map(|wave| {
            let mut xen = plain(wave as f64);
            let [left, right] = play(&mut xen, 0.5, &[on(57, 0)]);
            assert!(peak(&left) > 0.05, "{} is silent", WAVE_LABELS[wave]);
            assert!(peak(&right) > 0.05, "{} is silent", WAVE_LABELS[wave]);
            profile(window(&left, 0.25, 0.45), f0)
        })
        .collect();
    assert_all_distinct(&WAVE_LABELS, &profiles, |a, b| distance(a, b) > DISTINCT);
}

#[test]
fn a_generated_wave_morphs_from_its_attack_to_its_body() {
    let f0 = hz(57.0);
    let mut xen = plain(11.0);
    set(&mut xen, "P1 Wave Mod", 0.0);
    let [left, _] = play(&mut xen, 0.8, &[on(57, 0)]);
    let early = profile(window(&left, 0.0, 0.05), f0);
    let late = profile(window(&left, 0.6, 0.8), f0);
    assert!(distance(&early, &late) > DISTINCT * 4.0);
}

#[test]
fn each_partial_plays_alone() {
    for partial in 1..=4 {
        let mut xen = plain(0.0);
        set(&mut xen, "P1 On", 0.0);
        set(&mut xen, &format!("P{partial} On"), 1.0);
        set(&mut xen, &format!("P{partial} Wave"), 3.0);
        let [left, _] = play(&mut xen, 0.3, &[on(60, 0)]);
        assert!(peak(&left) > 0.05, "partial {partial} is silent");
    }
}

/// Partials `first` and `first + 1` on, a sine under a fifth-up saw.
fn pair(first: usize, structure: f64) -> Vec<f32> {
    let mut xen = plain(0.0);
    set(&mut xen, "P1 On", 0.0);
    let [master, slave] = [first, first + 1];
    set(&mut xen, &format!("P{master} On"), 1.0);
    set(&mut xen, &format!("P{master} Wave"), 3.0);
    set(&mut xen, &format!("P{master} Filter Type"), 0.0);
    set(&mut xen, &format!("P{slave} On"), 1.0);
    set(&mut xen, &format!("P{slave} Wave"), 0.0);
    set(&mut xen, &format!("P{slave} Coarse"), 7.0);
    set(&mut xen, &format!("P{slave} Filter Type"), 0.0);
    let name = if first == 1 {
        "Structure 1-2"
    } else {
        "Structure 3-4"
    };
    set(&mut xen, name, structure);
    set(&mut xen, &format!("{name} Amount"), 0.8);
    let [left, _] = play(&mut xen, 0.3, &[on(48, 0)]);
    left
}

#[test]
fn every_structure_changes_both_pairs() {
    for first in [1, 3] {
        let renders: Vec<Vec<f32>> = (0..STRUCTURE_LABELS.len())
            .map(|structure| pair(first, structure as f64))
            .collect();
        for render in &renders {
            assert!(peak(render) > 0.05, "pair {first} is silent");
        }
        assert_all_distinct(&STRUCTURE_LABELS, &renders, |a, b| {
            rms_difference(a, b) > DIFFERENT
        });
    }
}

#[test]
fn every_filter_type_shapes_the_saw_differently() {
    let f0 = hz(45.0);
    let profiles: Vec<[f64; HARMONICS]> = (0..FILTER_LABELS.len())
        .map(|kind| {
            let mut xen = plain(0.0);
            set(&mut xen, "P1 Filter Type", kind as f64);
            set(&mut xen, "P1 Cutoff", 600.0);
            set(&mut xen, "P1 Resonance", 0.5);
            set(&mut xen, "P1 Filter Env", 0.0);
            set(&mut xen, "P1 Key Follow", 0.0);
            let [left, _] = play(&mut xen, 0.4, &[on(45, 0)]);
            assert!(peak(&left) > 0.01, "{} is silent", FILTER_LABELS[kind]);
            profile(window(&left, 0.15, 0.4), f0)
        })
        .collect();
    assert_all_distinct(&FILTER_LABELS, &profiles, |a, b| distance(a, b) > DISTINCT);
}

#[test]
fn every_effect_type_changes_the_sound() {
    let renders: Vec<Vec<f32>> = (0..FX_LABELS.len())
        .map(|kind| {
            let mut xen = plain(0.0);
            set(&mut xen, "FX Type", kind as f64);
            set(&mut xen, "FX Mix", 1.0);
            set(&mut xen, "FX Depth", 0.8);
            set(&mut xen, "FX Rate", 3.0);
            set(&mut xen, "FX Time", 120.0);
            set(&mut xen, "FX Feedback", 0.5);
            set(&mut xen, "FX Tone", 3_000.0);
            let [left, right] = play(&mut xen, 0.6, &[on(52, 0), off(52, frames(0.3))]);
            assert!(peak(&left) > 0.02, "{} is silent", FX_LABELS[kind]);
            left.into_iter().chain(right).collect()
        })
        .collect();
    assert_all_distinct(&FX_LABELS, &renders, |a, b| {
        rms_difference(a, b) > DIFFERENT
    });
}

#[test]
fn sends_add_chorus_and_reverb() {
    let dry = play(&mut plain(0.0), 0.5, &[on(60, 0), off(60, frames(0.1))]);
    for send in ["Chorus Send", "Reverb Send"] {
        let mut xen = plain(0.0);
        set(&mut xen, send, 0.6);
        let wet = play(&mut xen, 0.5, &[on(60, 0), off(60, frames(0.1))]);
        assert!(rms_difference(&wet[0], &dry[0]) > DIFFERENT, "{send}");
    }
}

#[test]
fn key_and_velocity_ranges_choose_the_partials() {
    let mut xen = plain(3.0);
    set(&mut xen, "P1 Key Low", 60.0);
    set(&mut xen, "P1 Key High", 72.0);
    let [low, _] = play(&mut xen, 0.2, &[on(48, 0)]);
    assert_eq!(peak(&low), 0.0);
    let [inside, _] = play(&mut xen, 0.2, &[on(64, 0)]);
    assert!(peak(&inside) > 0.05);

    let mut xen = plain(3.0);
    set(&mut xen, "P1 Vel Low", 100.0);
    let [quiet, _] = play(&mut xen, 0.2, &[soft(60, 0.5, 0)]);
    assert_eq!(peak(&quiet), 0.0);
    let [hard, _] = play(&mut xen, 0.2, &[soft(60, 1.0, 0)]);
    assert!(peak(&hard) > 0.05);
}

#[test]
fn legato_glides_between_overlapping_notes() {
    let mut xen = plain(3.0);
    set(&mut xen, "Voice Mode", 2.0);
    set(&mut xen, "Portamento", 200.0);
    let [left, _] = play(&mut xen, 1.0, &[on(45, 0), on(57, frames(0.4))]);
    assert_pitch(pitch(window(&left, 0.2, 0.38), 110.0), 110.0, 5.0);
    let middle = pitch(window(&left, 0.48, 0.52), hz(51.0));
    assert!(middle > 115.0 && middle < 210.0, "mid-glide {middle} Hz");
    assert_pitch(pitch(window(&left, 0.75, 0.98), 220.0), 220.0, 5.0);
}

#[test]
fn mono_returns_to_the_held_note() {
    let mut xen = plain(3.0);
    set(&mut xen, "Voice Mode", 1.0);
    let events = [on(45, 0), on(57, frames(0.2)), off(57, frames(0.5))];
    let [left, _] = play(&mut xen, 0.9, &events);
    assert_pitch(pitch(window(&left, 0.3, 0.48), 220.0), 220.0, 5.0);
    assert_pitch(pitch(window(&left, 0.6, 0.85), 110.0), 110.0, 5.0);
}

#[test]
fn unison_spreads_copies_across_the_stereo_field() {
    let mut xen = plain(0.0);
    set(&mut xen, "Unison", 4.0);
    set(&mut xen, "Unison Detune (cents)", 40.0);
    let [left, right] = play(&mut xen, 0.4, &[on(60, 0)]);
    assert!(rms_difference(&left, &right) > DIFFERENT);
}

#[test]
fn a_macro_opens_the_filter_through_the_matrix() {
    let bright = |amount: f64| {
        let mut xen = plain(0.0);
        set(&mut xen, "P1 Filter Type", 1.0);
        set(&mut xen, "P1 Cutoff", 300.0);
        set(&mut xen, "P1 Filter Env", 0.0);
        set(&mut xen, "Mod 1 Source", 1.0);
        set(&mut xen, "Mod 1 Destination", 2.0);
        set(&mut xen, "Mod 1 Amount", 0.5);
        set(&mut xen, "Macro 1", amount);
        let [left, _] = play(&mut xen, 0.4, &[on(45, 0)]);
        let profile = profile(window(&left, 0.2, 0.4), hz(45.0));
        profile[4..].iter().sum::<f64>()
    };
    let closed = bright(0.0);
    let open = bright(1.0);
    assert!(open > closed * 2.0, "open {open}, closed {closed}");
}

#[test]
fn a_synced_lfo_follows_the_tempo() {
    let mut xen = plain(3.0);
    set(&mut xen, "P1 LFO 1 Amp", 1.0);
    // 1/4 at 120 BPM: one cycle per half second.
    set(&mut xen, "P1 LFO 1 Sync", 8.0);
    let transport = TransportInfo {
        tempo: 120.0,
        ..TransportInfo::default()
    };
    let [left, _] = play_at(&mut xen, 1.2, &[on(69, 0)], transport);
    let hop = frames(0.005);
    let levels: Vec<f32> = left.chunks(hop).map(peak).collect();
    let trough = |from: f64, to: f64| {
        let (from, to) = (frames(from) / hop, frames(to) / hop);
        let (index, _) = levels[from..to]
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &0.0));
        (from + index) as f64 * 0.005
    };
    let first = trough(0.05, 0.45);
    let second = trough(0.55, 0.95);
    assert!(
        ((second - first) - 0.5).abs() < 0.02,
        "troughs at {first} s and {second} s"
    );
}

#[test]
fn silence_stays_silent_and_extremes_stay_finite() {
    let mut xen = instance(XENOLOGY_ID);
    let [quiet, _] = play(&mut xen, 0.3, &[]);
    assert_eq!(peak(&quiet), 0.0);
    for high in [false, true] {
        let mut xen = instance(XENOLOGY_ID);
        set_all(&mut xen, high);
        let events = [on(0, 0), on(127, 100), on(60, 200), off(127, frames(0.2))];
        play(&mut xen, 0.6, &events);
    }
}

#[test]
fn the_editor_curves_stay_in_the_unit_square() {
    let xen = instance(XENOLOGY_ID);
    let params = xen.controller.params().to_vec();
    let value = |id: ParamId| {
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let layout = crate::builtin::editor_layout(XENOLOGY_ID, &params);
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
    assert_eq!(curves.len(), 8);
    for points in &curves {
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
}

#[test]
fn every_factory_preset_plays_clean_notes() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let setup = crate::ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == XENOLOGY_ID)
    {
        let mut xen = registry
            .instantiate(&preset.config, &setup)
            .expect("preset instantiates");
        let events = [
            on(48, 0),
            on(60, 0),
            off(48, frames(0.6)),
            off(60, frames(0.6)),
        ];
        let audio = play(&mut xen, 1.0, &events);
        let loudest = peak(&audio[0]).max(peak(&audio[1]));
        assert!(
            (0.05..0.98).contains(&loudest),
            "{}: peak {loudest}",
            entry.name
        );
        count += 1;
    }
    assert!(count >= 24, "{count} presets");
}
