//! Per-note expression changes one voice of the instruments that follow it.

use super::probe::{RATE, frames, instance, on, render};
use super::{FILAMENT_ID, FM_ID, PRISM_ID, SYNTH_ID, WAVETABLE_ID, XENOLOGY_ID};
use crate::{Event, EventKind, ExpressionKind, NoteExpressionEvent, TransportInfo};

/// The instruments that follow per-note expression.
const EXPRESSIVE: [&str; 4] = [WAVETABLE_ID, SYNTH_ID, FM_ID, FILAMENT_ID];
/// The instruments that follow the bend of a note and nothing else.
const BENDING: [&str; 2] = [PRISM_ID, XENOLOGY_ID];
/// The two keys played together, a fifth apart, and their pitches.
const LOW: (u8, f64) = (60, 261.63);
const HIGH: (u8, f64) = (67, 392.0);

fn express(key: u8, frame: usize, kind: ExpressionKind, value: f32) -> Event {
    Event {
        offset: frame as u32,
        kind: EventKind::NoteExpression(NoteExpressionEvent {
            key,
            channel: 0,
            note_id: None,
            kind,
            value,
        }),
    }
}

/// The left channel of both keys held, with `events` added.
fn chord(id: &str, events: &[Event]) -> Vec<f32> {
    let mut all = vec![on(LOW.0, 0), on(HIGH.0, 0)];
    all.extend_from_slice(events);
    let [left, _] = render(
        &mut instance(id),
        frames(0.4),
        &all,
        TransportInfo::default(),
    );
    left
}

/// How much of `samples` is a sine at `hz`, through a Hann window.
fn level(samples: &[f32], hz: f64) -> f64 {
    let turn = std::f64::consts::TAU;
    let length = samples.len() as f64;
    let (mut sine, mut cosine) = (0.0, 0.0);
    for (index, sample) in samples.iter().enumerate() {
        let at = index as f64;
        let hann = 0.5 - 0.5 * (turn * at / length).cos();
        let phase = turn * hz * at / f64::from(RATE);
        sine += f64::from(*sample) * hann * phase.sin();
        cosine += f64::from(*sample) * hann * phase.cos();
    }
    sine.hypot(cosine) / length
}

#[test]
fn a_bend_moves_its_own_voice_only() {
    let semitone = 2.0_f64.powf(1.0 / 12.0);
    let window = frames(0.1)..frames(0.4);
    for id in EXPRESSIVE.into_iter().chain(BENDING) {
        let plain = chord(id, &[]);
        let bent = chord(id, &[express(LOW.0, 10, ExpressionKind::Bend, 1.0)]);
        let levels = |audio: &[f32]| {
            [LOW.1, LOW.1 * semitone, HIGH.1, HIGH.1 * semitone]
                .map(|hz| level(&audio[window.clone()], hz))
        };
        let (before, after) = (levels(&plain), levels(&bent));
        assert!(after[0] < before[0] * 0.1, "{id}: {before:?} {after:?}");
        assert!(after[1] > before[0] * 0.5, "{id}: {before:?} {after:?}");
        let kept = after[2] / before[2];
        assert!((kept - 1.0).abs() < 0.1, "{id}: {before:?} {after:?}");
        assert!(after[3] < after[2] * 0.1, "{id}: {before:?} {after:?}");
    }
}

#[test]
fn neutral_expression_changes_no_sample() {
    let neutral = ExpressionKind::ALL.map(|kind| express(LOW.0, 10, kind, kind.neutral()));
    // Prism and Xenology work in control blocks that any event cuts short, so
    // they are compared with a run that has an idle event at the same frame.
    let idle = Event {
        offset: 10,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 0.0,
        },
    };
    for id in EXPRESSIVE {
        assert_eq!(chord(id, &[]), chord(id, &neutral), "{id}");
    }
    for id in BENDING {
        assert_eq!(chord(id, &[idle]), chord(id, &neutral), "{id}");
    }
}

#[test]
fn pressure_and_timbre_are_heard_and_do_not_reach_the_next_note() {
    for id in EXPRESSIVE {
        for kind in [ExpressionKind::Pressure, ExpressionKind::Timbre] {
            let plain = chord(id, &[]);
            let changed = chord(id, &[express(LOW.0, 10, kind, 1.0)]);
            let moved = plain
                .iter()
                .zip(&changed)
                .any(|(a, b)| (a - b).abs() > 0.001);
            assert!(moved, "{id} ignores {kind:?}");
        }
        // Expression sent before the key is down belongs to no voice.
        let early = express(LOW.0, 0, ExpressionKind::Bend, 7.0);
        let mut events = vec![early];
        events.extend([on(LOW.0, 0), on(HIGH.0, 0)]);
        let [left, _] = render(
            &mut instance(id),
            frames(0.4),
            &events,
            TransportInfo::default(),
        );
        assert_eq!(left, chord(id, &[]), "{id}");
    }
}
