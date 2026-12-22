use super::params::SPECS;
use super::{STEPBASS_ID, StepBass};
use crate::builtin::probe::*;
use crate::{ParamId, ProcessSetup, Processor, TransportInfo};

const TEMPO: f64 = 120.0;
const FRAMES_PER_BEAT: f64 = RATE as f64 * 60.0 / TEMPO;

fn playing(position_beats: f64) -> TransportInfo {
    TransportInfo {
        playing: true,
        tempo: TEMPO,
        position_beats,
        beats_per_bar: 4,
    }
}

/// A prepared Step Bass with the sequencer on and `values` set by name.
fn sequenced(values: &[(&str, f64)]) -> StepBass {
    let mut bass = StepBass::new();
    bass.prepare(&ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    });
    for &(name, value) in [("Sequencer", 1.0)].iter().chain(values) {
        let id = SPECS.iter().position(|spec| spec.0 == name).expect(name);
        bass.set_param(ParamId(id as u32), value);
    }
    bass
}

#[test]
fn played_notes_are_tuned() {
    let mut bass = instance(STEPBASS_ID);
    set(&mut bass, "Cutoff", 12_000.0);
    set(&mut bass, "Resonance", 0.0);
    set(&mut bass, "Env Mod", 0.0);
    let audio = render(
        &mut bass,
        frames(0.5),
        &[on(45, 0)],
        TransportInfo::default(),
    );
    assert_clean(&audio);
    assert!(peak(&audio[0]) > 0.1);
    assert_pitch(pitch(&audio[0][frames(0.1)..], 110.0), 110.0, 5.0);
}

#[test]
fn steps_land_on_the_tempo_grid() {
    let mut bass = sequenced(&[]);
    let start = 0.1;
    let length = frames(2.0);
    let audio = render_processor(&mut bass, length, &[on(48, 0)], playing(start));
    assert_clean(&audio);
    let onsets = &bass.onsets;
    assert_eq!(onsets[0], 0, "the held step starts at once");
    let expected: Vec<usize> = (1..)
        .map(|step| ((f64::from(step) * 0.25 - start) * FRAMES_PER_BEAT).round() as usize)
        .take_while(|&frame| frame < length)
        .collect();
    assert_eq!(onsets.len() - 1, expected.len());
    for (observed, expected) in onsets[1..].iter().zip(&expected) {
        assert!(
            observed.abs_diff(*expected) <= 1,
            "onset at {observed}, expected {expected}"
        );
    }
}

#[test]
fn the_rate_off_steps_and_slides_shape_the_pattern() {
    let mut bass = sequenced(&[
        ("Step Rate", 0.0),
        ("Length", 4.0),
        ("Step 2 On", 0.0),
        ("Step 3 Slide", 1.0),
    ]);
    let audio = render_processor(&mut bass, frames(2.0), &[on(48, 0)], playing(0.0));
    assert_clean(&audio);
    // 1/8 steps at 120 BPM are 0.25 s: steps 1, 3 (4 slides from 3) of each
    // four-step bar start notes, so two onsets per second.
    let step = (0.5 * FRAMES_PER_BEAT) as usize;
    assert_eq!(bass.onsets, vec![0, 2 * step, 4 * step, 6 * step]);
}

#[test]
fn a_stopped_transport_runs_from_the_key_press() {
    let mut bass = sequenced(&[]);
    let press = 1_000;
    let audio = render_processor(
        &mut bass,
        frames(1.0),
        &[on(48, press)],
        TransportInfo::default(),
    );
    assert!(peak(&audio[0]) > 0.05);
    let onsets = &bass.onsets;
    let step = (0.25 * FRAMES_PER_BEAT) as usize;
    for (index, onset) in onsets.iter().enumerate() {
        assert!(
            onset.abs_diff(press + index * step) <= 1,
            "onset {index} at {onset}"
        );
    }
    assert!(onsets.len() >= 7);
}

#[test]
fn releasing_the_key_stops_the_pattern() {
    let mut bass = sequenced(&[]);
    let audio = render_processor(
        &mut bass,
        frames(1.0),
        &[on(48, 0), off(48, frames(0.3))],
        playing(0.0),
    );
    assert_eq!(peak(&audio[0][frames(0.4)..]), 0.0);
}

#[test]
fn extreme_settings_stay_finite() {
    for high in [false, true] {
        for sequencer in [0.0, 1.0] {
            let mut bass = instance(STEPBASS_ID);
            set_all(&mut bass, high);
            set(&mut bass, "Sequencer", sequencer);
            set(&mut bass, "Level", 1.0);
            let events = [
                on(0, 0),
                on(127, 100),
                off(127, frames(0.5)),
                off(0, frames(0.6)),
            ];
            let audio = render(&mut bass, frames(1.0), &events, playing(0.0));
            assert_clean(&audio);
            assert!(peak(&audio[0]) > 0.0 || !high);
            assert_eq!(peak(&audio[0][frames(0.7)..]), 0.0);
        }
    }
}

/// The ladder saturates a saw with resonance fed back, which is not
/// symmetric, so the raw voice drifts off zero. The output must not.
#[test]
fn a_held_note_has_no_dc_offset() {
    for wave in [0.0, 1.0] {
        let mut bass = instance(STEPBASS_ID);
        set(&mut bass, "Wave", wave);
        let audio = render(
            &mut bass,
            frames(2.0),
            &[on(36, 0)],
            TransportInfo::default(),
        );
        assert_clean(&audio);
        let held = &audio[0][frames(0.5)..];
        let mean = held.iter().map(|&s| f64::from(s)).sum::<f64>() / held.len() as f64;
        let level = f64::from(peak(held));
        assert!(level > 0.05, "wave {wave}: peak {level}");
        assert!(
            mean.abs() < level * 1.0e-3,
            "wave {wave}: mean {mean} against peak {level}"
        );
    }
}

#[test]
fn stopping_the_transport_ends_a_key_whose_note_off_was_lost() {
    let mut bass = sequenced(&[]);
    let audio = render_processor(&mut bass, frames(1.0), &[on(48, 0)], playing(0.0));
    assert!(peak(&audio[0]) > 0.05);
    // Stopped, and the key's note off never arrives.
    let stopped = render_processor(&mut bass, frames(10.0), &[], TransportInfo::default());
    assert_eq!(peak(&stopped[0][frames(0.1)..]), 0.0);
}

#[test]
fn a_key_pressed_while_stopped_still_runs_the_pattern() {
    let mut bass = sequenced(&[]);
    render_processor(&mut bass, frames(0.5), &[], playing(0.0));
    let stopped = render_processor(
        &mut bass,
        frames(1.0),
        &[on(48, 100)],
        TransportInfo::default(),
    );
    assert!(peak(&stopped[0][frames(0.5)..]) > 0.05);
}
