use super::STRAND_ID;
use crate::TransportInfo;
use crate::builtin::probe::*;

#[test]
fn a_pluck_is_tuned_across_the_range() {
    for (key, hz) in [(45, 110.0), (57, 220.0), (69, 440.0), (81, 880.0)] {
        let mut string = instance(STRAND_ID);
        let audio = render(
            &mut string,
            frames(0.6),
            &[on(key, 0)],
            TransportInfo::default(),
        );
        assert_clean(&audio);
        assert!(peak(&audio[0]) > 0.05, "key {key} is silent");
        assert_pitch(pitch(&audio[0][frames(0.1)..], hz), hz, 8.0);
    }
}

#[test]
fn decay_and_release_shorten_the_tail() {
    let mut long = instance(STRAND_ID);
    set(&mut long, "Decay", 8_000.0);
    let mut short = instance(STRAND_ID);
    set(&mut short, "Decay", 200.0);
    let events = [on(57, 0)];
    let long = render(&mut long, frames(1.0), &events, TransportInfo::default());
    let short = render(&mut short, frames(1.0), &events, TransportInfo::default());
    let tail = frames(0.8)..;
    assert!(peak(&long[0][tail.clone()]) > 10.0 * peak(&short[0][tail]));

    let mut released = instance(STRAND_ID);
    set(&mut released, "Release", 20.0);
    let audio = render(
        &mut released,
        frames(1.0),
        &[on(57, 0), off(57, frames(0.2))],
        TransportInfo::default(),
    );
    assert_eq!(peak(&audio[0][frames(0.9)..]), 0.0);
}

#[test]
fn the_bow_sustains_while_held_and_stops_after_release() {
    let mut string = instance(STRAND_ID);
    set(&mut string, "Mode", 1.0);
    let audio = render(
        &mut string,
        frames(2.0),
        &[on(57, 0), off(57, frames(1.5))],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert!(
        peak(&audio[0][frames(1.0)..frames(1.5)]) > 0.02,
        "bow does not sustain"
    );
    assert_pitch(
        pitch(&audio[0][frames(0.6)..frames(1.4)], 220.0),
        220.0,
        50.0,
    );
    assert!(peak(&audio[0][frames(1.95)..]) < 0.01);
}

#[test]
fn extreme_settings_stay_finite() {
    for mode in [0.0, 1.0] {
        for high in [false, true] {
            let mut string = instance(STRAND_ID);
            set_all(&mut string, high);
            set(&mut string, "Mode", mode);
            set(&mut string, "Decay", 400.0);
            set(&mut string, "Bow Release", 30.0);
            let events = [
                on(0, 0),
                on(127, 0),
                on(64, 7),
                off(0, frames(0.5)),
                off(127, frames(0.5)),
                off(64, frames(0.5)),
            ];
            let audio = render(&mut string, frames(6.0), &events, TransportInfo::default());
            assert_clean(&audio);
            assert!(
                peak(&audio[0][frames(5.5)..]) < 1e-3,
                "mode {mode} high {high}"
            );
        }
    }
}
