//! A note's fine pitch moves every built-in instrument by that many cents,
//! for that note only. Instruments that need a sample or a patch to sound
//! tonal test it beside their own tests.

use super::probe::{assert_half_semitone_up, detuned, frames, instance, note, pitch, render};
use super::{
    DRUMS_ID, FILAMENT_ID, FM_ID, HEXFM_ID, KICK_ID, PRISM_ID, SAMPLER_ID, STACK_ID, STEPBASS_ID,
    STRAND_ID, SYNTH_ID, THUMP_ID, TINES_ID, TRIOSC_ID, WAVETABLE_ID, XENOLOGY_ID,
};
use crate::{Event, EventKind, NoteEvent, TransportInfo};

/// Instruments that sound tonal at their defaults: id, key, the pitch to
/// look near and the window to measure in, in seconds.
const TONAL: [(&str, u8, f64, (f64, f64)); 17] = [
    (SYNTH_ID, 60, 261.63, (0.1, 0.3)),
    (TRIOSC_ID, 60, 261.63, (0.1, 0.3)),
    (STACK_ID, 60, 261.63, (0.1, 0.3)),
    (KICK_ID, 48, 130.81, (0.1, 0.3)),
    (SAMPLER_ID, 60, 261.63, (0.1, 0.3)),
    (FM_ID, 60, 261.63, (0.1, 0.3)),
    (PRISM_ID, 60, 261.63, (0.1, 0.3)),
    (HEXFM_ID, 60, 261.63, (0.1, 0.3)),
    (STRAND_ID, 60, 261.63, (0.1, 0.3)),
    (STEPBASS_ID, 48, 130.81, (0.1, 0.3)),
    (THUMP_ID, 48, 130.81, (0.1, 0.3)),
    (XENOLOGY_ID, 60, 261.63, (0.1, 0.3)),
    (TINES_ID, 60, 261.63, (0.1, 0.3)),
    (WAVETABLE_ID, 60, 261.63, (0.1, 0.3)),
    (FILAMENT_ID, 60, 261.63, (0.1, 0.3)),
    // The mid tom and the kick of the drum synth; the hats are noise.
    (DRUMS_ID, 45, 123.0, (0.15, 0.35)),
    (DRUMS_ID, 36, 65.41, (0.1, 0.3)),
];

fn on(note: NoteEvent) -> Event {
    Event {
        offset: 0,
        kind: EventKind::NoteOn(note),
    }
}

/// Renders one note on a fresh instance and returns the left channel over
/// `window`.
fn left(id: &str, note: NoteEvent, (from, to): (f64, f64)) -> Vec<f32> {
    let mut synth = instance(id);
    let [left, _] = render(
        &mut synth,
        frames(to),
        &[on(note)],
        TransportInfo::default(),
    );
    left[frames(from)..].to_vec()
}

#[test]
fn fifty_cents_of_fine_pitch_sounds_half_a_semitone_up() {
    for (id, key, expected, window) in TONAL {
        let plain = left(id, detuned(key, 0.0), window);
        let up = left(id, detuned(key, 50.0), window);
        assert_half_semitone_up(&plain, &up, expected);
    }
}

#[test]
fn no_fine_pitch_plays_exactly_as_before() {
    for (id, key, expected, window) in TONAL {
        let plain = left(id, note(key), window);
        assert_eq!(plain, left(id, detuned(key, 0.0), window), "{id}");
        // A detuned note does not move the next one.
        let mut synth = instance(id);
        let second = frames(window.1);
        let [audio, _] = render(
            &mut synth,
            second + frames(window.1),
            &[
                on(detuned(key, 50.0)),
                Event {
                    offset: frames(window.0) as u32,
                    kind: EventKind::NoteOff(note(key)),
                },
                Event {
                    offset: second as u32,
                    kind: EventKind::NoteOn(note(key)),
                },
            ],
            TransportInfo::default(),
        );
        let later = &audio[second + frames(window.0)..];
        let cents = 1200.0 * (pitch(later, expected) / pitch(&plain, expected)).log2();
        assert!(
            cents.abs() < 2.0,
            "{id}: the next note is {cents:.2} cents off"
        );
    }
}
