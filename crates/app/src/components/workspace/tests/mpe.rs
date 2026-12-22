//! MPE messages reach the engine as expression of the right note.

use std::time::Instant;

use gpui::TestAppContext;
use studio_core::{Edit, EngineCommand, ExpressionKind, MpeMode, MpeSettings};
use studio_state::AppState;

use super::{Harness, launch};
use crate::audio::midi::{Event, parse};

fn play(app: &mut Harness, messages: &[&[u8]]) {
    let workspace = app.workspace.clone();
    app.cx.update(|_, cx| {
        workspace.update(cx, |workspace, cx| {
            for data in messages {
                let (channel, message) = parse(data).unwrap();
                let event = Event {
                    port: 0,
                    channel,
                    message,
                    received_at: Instant::now(),
                };
                workspace.midi_event(event, cx);
            }
        });
    });
}

/// Every note and expression command since the last call: what happened,
/// the key and the value.
fn heard(app: &Harness) -> Vec<(&'static str, u8, f32)> {
    app.commands
        .borrow_mut()
        .drain(..)
        .filter_map(|command| match command {
            EngineCommand::NoteOn { key, .. } => Some(("on", key, 0.0)),
            EngineCommand::NoteOff { key, .. } => Some(("off", key, 0.0)),
            EngineCommand::NoteExpression {
                key, kind, value, ..
            } => {
                let kind = match kind {
                    ExpressionKind::Bend => "bend",
                    ExpressionKind::Pressure => "pressure",
                    ExpressionKind::Timbre => "timbre",
                };
                Some((kind, key, value))
            }
            EngineCommand::PitchBend { value, .. } => Some(("wheel", 0, value)),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn each_mpe_note_gets_its_own_expression(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.cx.update(|_, cx| {
        let mpe = MpeSettings {
            mode: MpeMode::Lower,
            members: 4,
            bend_range: 48,
        };
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            store.apply(Edit::SetMpe { mpe }, cx).unwrap();
        });
    });
    app.settle();
    heard(&app);

    // The bend sent ahead of a note belongs to it.
    play(
        &mut app,
        &[
            &[0xe2, 0x00, 0x00],
            &[0x91, 60, 100],
            &[0x92, 64, 100],
            &[0xe1, 0x7f, 0x7f],
            &[0xd2, 127],
            &[0xb1, 74, 0],
        ],
    );
    assert_eq!(
        heard(&app),
        [
            ("on", 60, 0.0),
            ("on", 64, 0.0),
            ("bend", 64, -48.0),
            ("bend", 60, 48.0),
            ("pressure", 64, 1.0),
            ("timbre", 60, 0.0),
        ]
    );

    // The master channel's wheel and pedal are for the whole zone.
    play(
        &mut app,
        &[
            &[0xe0, 0x7f, 0x7f],
            &[0xb0, 64, 127],
            &[0x81, 60, 0],
            &[0xb0, 64, 0],
        ],
    );
    assert_eq!(heard(&app), [("wheel", 0, 1.0), ("off", 60, 0.0)]);
}

#[gpui::test]
fn without_a_zone_every_channel_stays_ordinary_midi(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.settle();
    heard(&app);
    play(
        &mut app,
        &[&[0x91, 60, 100], &[0xe1, 0x7f, 0x7f], &[0xd1, 127]],
    );
    assert_eq!(heard(&app), [("on", 60, 0.0), ("wheel", 0, 1.0)]);
}
