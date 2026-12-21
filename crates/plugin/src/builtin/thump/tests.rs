use super::THUMP_ID;
use crate::builtin::instrument::hz;
use crate::builtin::probe::*;
use crate::{Event, EventKind, ProcessorInstance, TransportInfo};

/// A Thump with a clean sine: no drive, open tone, a long decay.
fn clean() -> ProcessorInstance {
    let mut thump = instance(THUMP_ID);
    set(&mut thump, "Drive", 0.0);
    set(&mut thump, "Tone", 20_000.0);
    set(&mut thump, "Decay", 8_000.0);
    thump
}

fn play(thump: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> Vec<f32> {
    let audio = render(thump, frames(seconds), events, TransportInfo::default());
    assert_clean(&audio);
    let [left, _] = audio;
    left
}

fn window(samples: &[f32], from: f64, to: f64) -> &[f32] {
    &samples[frames(from)..frames(to)]
}

#[test]
fn the_drop_settles_on_the_note_pitch() {
    let mut thump = clean();
    set(&mut thump, "Drop", 24.0);
    set(&mut thump, "Drop Time", 100.0);
    let audio = play(&mut thump, 0.7, &[on(45, 0)]);
    assert!(peak(&audio) > 0.1);
    assert_pitch(pitch(window(&audio, 0.3, 0.6), 110.0), 110.0, 5.0);
}

#[test]
fn overlapping_notes_glide_over_the_glide_time() {
    let mut thump = clean();
    set(&mut thump, "Drop", 0.0);
    set(&mut thump, "Glide", 400.0);
    let start = 0.5;
    let audio = play(&mut thump, 1.2, &[on(45, 0), on(57, frames(start))]);
    assert_pitch(pitch(window(&audio, 0.3, 0.48), 110.0), 110.0, 5.0);
    // A linear sweep in semitones: a quarter, half and three quarters of the
    // way through it, the pitch is 3, 6 and 9 semitones up.
    for (fraction, key) in [(0.25, 48.0), (0.5, 51.0), (0.75, 54.0)] {
        let at = start + 0.4 * fraction;
        let expected = hz(key);
        assert_pitch(
            pitch(window(&audio, at - 0.02, at + 0.02), expected),
            expected,
            40.0,
        );
    }
    assert_pitch(pitch(window(&audio, 0.95, 1.15), 220.0), 220.0, 5.0);
}

#[test]
fn releasing_the_top_note_glides_back_to_the_held_one() {
    let mut thump = clean();
    set(&mut thump, "Drop", 0.0);
    set(&mut thump, "Glide", 50.0);
    let events = [on(45, 0), on(57, frames(0.2)), off(57, frames(0.5))];
    let audio = play(&mut thump, 0.9, &events);
    assert_pitch(pitch(window(&audio, 0.3, 0.48), 220.0), 220.0, 5.0);
    assert_pitch(pitch(window(&audio, 0.6, 0.85), 110.0), 110.0, 5.0);
}

#[test]
fn pitch_bend_moves_the_note() {
    let mut thump = clean();
    set(&mut thump, "Drop", 0.0);
    let bend = Event {
        offset: 0,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    };
    let audio = play(&mut thump, 0.5, &[bend, on(45, 0)]);
    let expected = hz(45.0 + crate::config::PITCH_BEND_RANGE_SEMITONES);
    assert_pitch(pitch(window(&audio, 0.2, 0.45), expected), expected, 5.0);
}

#[test]
fn the_kick_layer_lands_at_its_offset() {
    let press = 1_000;
    for offset in [0.0, 12.0, 30.0] {
        let mut with = clean();
        set(&mut with, "Kick Offset", offset);
        set(&mut with, "Kick Level", 1.0);
        let mut without = clean();
        set(&mut without, "Kick Offset", offset);
        let layered = play(&mut with, 0.2, &[on(36, press)]);
        let plain = play(&mut without, 0.2, &[on(36, press)]);
        let onset = layered
            .iter()
            .zip(&plain)
            .position(|(a, b)| (a - b).abs() > 1e-4)
            .expect("the kick sounds");
        let expected = press + frames(offset / 1_000.0);
        assert!(
            onset.abs_diff(expected) <= frames(0.001),
            "offset {offset} ms: onset at {onset}, expected {expected}"
        );
    }
}

#[test]
fn body_softens_the_attack() {
    let first = |body: f64| {
        let mut thump = clean();
        set(&mut thump, "Body", body);
        peak(window(&play(&mut thump, 0.1, &[on(36, 0)]), 0.0, 0.005))
    };
    let hard = first(0.0);
    let soft = first(1.0);
    assert!(hard > 0.05, "hard attack {hard}");
    assert!(soft < hard * 0.25, "soft {soft} against hard {hard}");
}

#[test]
fn silence_stays_silent_and_extremes_stay_finite() {
    let mut thump = instance(THUMP_ID);
    let quiet = play(&mut thump, 0.5, &[]);
    assert_eq!(peak(&quiet), 0.0);
    for high in [false, true] {
        let mut thump = instance(THUMP_ID);
        set_all(&mut thump, high);
        set(&mut thump, "Release", 5.0);
        set(&mut thump, "Decay", 20.0);
        set(&mut thump, "Hold", 0.0);
        let events = [
            on(0, 0),
            on(127, 100),
            off(127, frames(0.2)),
            off(0, frames(0.3)),
        ];
        let audio = play(&mut thump, 1.0, &events);
        assert_eq!(peak(&audio[frames(0.8)..]), 0.0, "high {high}");
    }
}

#[test]
fn every_factory_preset_plays_a_clean_note() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let setup = crate::ProcessSetup {
        sample_rate: RATE,
        max_block_frames: BLOCK,
    };
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == THUMP_ID)
    {
        let mut thump = registry
            .instantiate(&preset.config, &setup)
            .expect("preset instantiates");
        let audio = play(&mut thump, 0.6, &[on(36, 0), off(36, frames(0.4))]);
        let loudest = peak(&audio);
        assert!(
            (0.05..0.95).contains(&loudest),
            "{}: peak {loudest}",
            entry.name
        );
        count += 1;
    }
    assert!(count >= 4, "{count} Thump presets");
}

/// A note on that carries a glide, as the engine sends a Porta or Slide note.
fn gliding(key: u8, frame: usize, glide: crate::NoteGlide) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteOn(crate::NoteEvent { glide, ..note(key) }),
    }
}

#[test]
fn a_portamento_note_glides_from_the_previous_key_without_overlap() {
    let mut thump = clean();
    set(&mut thump, "Drop", 0.0);
    // The knob is off: the note's own glide time is what plays.
    set(&mut thump, "Glide", 0.0);
    let start = 0.5;
    let glide = crate::NoteGlide::Portamento {
        from: 45,
        frames: frames(0.4) as u32,
    };
    let events = [
        on(45, 0),
        off(45, frames(0.45)),
        gliding(57, frames(start), glide),
    ];
    let audio = play(&mut thump, 1.2, &events);
    let at = start + 0.2;
    assert_pitch(
        pitch(window(&audio, at - 0.02, at + 0.02), hz(51.0)),
        hz(51.0),
        40.0,
    );
    assert_pitch(pitch(window(&audio, 0.95, 1.15), 220.0), 220.0, 5.0);
}

#[test]
fn a_slide_note_bends_the_sounding_note_and_keeps_it() {
    let mut thump = clean();
    set(&mut thump, "Drop", 0.0);
    let glide = crate::NoteGlide::Slide {
        frames: frames(0.1) as u32,
    };
    let events = [
        on(45, 0),
        gliding(57, frames(0.3), glide),
        off(57, frames(0.5)),
    ];
    let audio = play(&mut thump, 0.9, &events);
    assert_pitch(pitch(window(&audio, 0.1, 0.28), 110.0), 110.0, 5.0);
    // The slide's own note off leaves the bent note sounding at its key.
    assert_pitch(pitch(window(&audio, 0.6, 0.85), 220.0), 220.0, 5.0);
}
