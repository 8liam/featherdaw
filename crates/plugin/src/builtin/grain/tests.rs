use std::f64::consts::TAU;

use super::GRAIN_ID;
use super::GrainCloud;
use crate::TransportInfo;
use crate::builtin::probe::*;
use crate::builtin::sampler::sample::Sample;

/// One second of a 440 Hz sine at the test rate.
fn sine() -> Sample {
    let rate = f64::from(RATE);
    Sample {
        rate,
        frames: (0..RATE)
            .map(|index| {
                let value = (TAU * 440.0 * f64::from(index) / rate).sin() as f32 * 0.8;
                [value, value]
            })
            .collect(),
    }
}

#[test]
fn the_default_sample_makes_sound() {
    let mut cloud = instance(GRAIN_ID);
    let audio = render(
        &mut cloud,
        frames(0.5),
        &[on(57, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert!(peak(&audio[0]) > 0.05);
}

#[test]
fn grains_follow_the_key_and_the_pitch_control() {
    for (key, pitch_offset, reverse, hz) in [
        (69, 0.0, 0.0, 440.0),
        (81, 0.0, 0.0, 880.0),
        (69, -12.0, 0.0, 220.0),
        (69, 0.0, 1.0, 440.0),
    ] {
        let mut cloud = GrainCloud::instance(sine());
        set(&mut cloud, "Root Key (MIDI)", 69.0);
        set(&mut cloud, "Pitch", pitch_offset);
        set(&mut cloud, "Reverse", reverse);
        set(&mut cloud, "Stereo Spread", 0.0);
        let audio = render(
            &mut cloud,
            frames(0.6),
            &[on(key, 0)],
            TransportInfo::default(),
        );
        assert_clean(&audio);
        assert_pitch(pitch(&audio[0][frames(0.2)..], hz), hz, 15.0);
    }
}

#[test]
fn a_released_cloud_falls_silent() {
    let mut cloud = GrainCloud::instance(sine());
    set(&mut cloud, "Release", 50.0);
    let audio = render(
        &mut cloud,
        frames(1.0),
        &[on(69, 0), off(69, frames(0.3))],
        TransportInfo::default(),
    );
    assert!(peak(&audio[0][..frames(0.3)]) > 0.05);
    assert_eq!(peak(&audio[0][frames(0.7)..]), 0.0);
}

#[test]
fn extreme_settings_stay_finite() {
    for window in 0..4 {
        for high in [false, true] {
            let mut cloud = GrainCloud::instance(sine());
            set_all(&mut cloud, high);
            set(&mut cloud, "Window", f64::from(window));
            set(&mut cloud, "Release", 100.0);
            let events = [
                on(0, 0),
                on(127, 0),
                on(60, 3),
                off(0, frames(0.5)),
                off(127, frames(0.5)),
                off(60, frames(0.5)),
            ];
            let audio = render(&mut cloud, frames(2.0), &events, TransportInfo::default());
            assert_clean(&audio);
            assert_eq!(
                peak(&audio[0][frames(1.5)..]),
                0.0,
                "window {window} high {high}"
            );
        }
    }
}

#[test]
fn fine_pitch_moves_the_grains_half_a_semitone() {
    let play = |cents: f32| {
        let mut cloud = GrainCloud::instance(sine());
        set(&mut cloud, "Root Key (MIDI)", 69.0);
        set(&mut cloud, "Stereo Spread", 0.0);
        // One long grain at a time, so overlaps do not comb the tone.
        set(&mut cloud, "Density", 1.0);
        set(&mut cloud, "Grain Size", 500.0);
        set(&mut cloud, "Spray", 0.0);
        set(&mut cloud, "Position Spread", 0.0);
        let event = crate::Event {
            offset: 0,
            kind: crate::EventKind::NoteOn(detuned(69, cents)),
        };
        let [left, _] = render(&mut cloud, frames(0.6), &[event], TransportInfo::default());
        left[frames(0.1)..frames(0.4)].to_vec()
    };
    assert_half_semitone_up(&play(0.0), &play(50.0), 440.0);
}
