use super::HEXFM_ID;
use crate::TransportInfo;
use crate::builtin::probe::*;

#[test]
fn the_default_patch_is_a_tuned_sine() {
    let mut synth = instance(HEXFM_ID);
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
fn the_matrix_modulates_without_shifting_the_fundamental() {
    let mut synth = instance(HEXFM_ID);
    set(&mut synth, "Op 2 to Op 1", 0.4);
    set(&mut synth, "Op 2 Ratio", 2.0);
    set(&mut synth, "Op 3 to Op 2", 0.3);
    set(&mut synth, "Op 3 Feedback", 0.5);
    let plain = render(
        &mut instance(HEXFM_ID),
        frames(0.3),
        &[on(57, 0)],
        TransportInfo::default(),
    );
    let audio = render(
        &mut synth,
        frames(0.3),
        &[on(57, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert_ne!(plain[0], audio[0]);
    assert_pitch(pitch(&audio[0][frames(0.1)..], 220.0), 220.0, 10.0);
}

#[test]
fn a_fixed_operator_ignores_the_key() {
    let mut synth = instance(HEXFM_ID);
    set(&mut synth, "Op 1 Fixed", 1.0);
    set(&mut synth, "Op 1 Fixed Freq", 300.0);
    let audio = render(
        &mut synth,
        frames(0.3),
        &[on(40, 0)],
        TransportInfo::default(),
    );
    assert_pitch(pitch(&audio[0][frames(0.1)..], 300.0), 300.0, 5.0);
}

#[test]
fn extreme_settings_stay_finite_and_release_to_silence() {
    for high in [false, true] {
        let mut synth = instance(HEXFM_ID);
        set_all(&mut synth, high);
        set(&mut synth, "Op 1 Release", 50.0);
        let events = [
            on(127, 0),
            on(0, 0),
            on(60, 10),
            off(127, frames(0.2)),
            off(0, frames(0.2)),
            off(60, frames(0.2)),
        ];
        let audio = render(&mut synth, frames(12.0), &events, TransportInfo::default());
        assert_clean(&audio);
        assert_eq!(
            peak(&audio[0][frames(11.5)..]),
            0.0,
            "tail with high={high}"
        );
    }
}

#[test]
fn ring_modulation_with_no_input_is_silent() {
    let mut synth = instance(HEXFM_ID);
    set(&mut synth, "Op 1 Ring", 1.0);
    let audio = render(
        &mut synth,
        frames(0.2),
        &[on(60, 0)],
        TransportInfo::default(),
    );
    assert_eq!(peak(&audio[0]), 0.0);
}
