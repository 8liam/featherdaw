#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use super::*;
use crate::automation::{ChannelAutomation, MixerAutomation};
use crate::ids::ChannelId;

fn cc(number: u8, value: u16) -> ControlInput {
    ControlInput {
        channel: 0,
        source: LinkSource::Cc,
        number,
        value,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn volume() -> LinkTarget {
    LinkTarget::Value(AutomationTarget::Channel {
        channel: ChannelId(1),
        param: ChannelAutomation::Volume,
    })
}

#[test]
fn ranges_and_curves_shape_absolute_values() {
    let mut link = ControllerLink::cc(7, volume());
    assert!(close(link.absolute_position(&cc(7, 0)), 0.0));
    assert!(close(link.absolute_position(&cc(7, 127)), 1.0));
    link.min = 0.25;
    link.max = 0.75;
    assert!(close(link.absolute_position(&cc(7, 127)), 0.75));
    assert!(close(link.absolute_position(&cc(7, 0)), 0.25));
    // max below min inverts within the range.
    link.min = 0.8;
    link.max = 0.2;
    assert!(close(link.absolute_position(&cc(7, 127)), 0.2));

    assert!(close(shape(LinkCurve::Inverted, 0.25), 0.75));
    for curve in [LinkCurve::Linear, LinkCurve::Log, LinkCurve::InvertedLog] {
        assert!(close(shape(curve, 0.0), 0.0), "{curve:?}");
        assert!(close(shape(curve, 1.0), 1.0), "{curve:?}");
    }
    assert!(shape(LinkCurve::Log, 0.5) < 0.5, "log is fine low");
    assert!(shape(LinkCurve::InvertedLog, 0.5) > 0.5);
    let bend = ControlInput {
        channel: 3,
        source: LinkSource::PitchBend,
        number: 0,
        value: PITCH_BEND_MAX,
    };
    assert!(close(bend.unit(), 1.0));
}

#[test]
fn relative_modes_decode_ticks() {
    use EncoderMode::*;
    for (mode, value, ticks) in [
        (TwosComplement, 1, 1),
        (TwosComplement, 3, 3),
        (TwosComplement, 127, -1),
        (TwosComplement, 125, -3),
        (SignMagnitude, 1, 1),
        (SignMagnitude, 65, -1),
        (SignMagnitude, 67, -3),
        (BinaryOffset, 65, 1),
        (BinaryOffset, 63, -1),
        (BinaryOffset, 64, 0),
        (Absolute, 100, 0),
    ] {
        assert_eq!(relative_ticks(mode, value), ticks, "{mode:?} {value}");
    }
}

#[test]
fn relative_links_step_from_the_current_value_and_stay_in_range() {
    let mut link = ControllerLink::cc(20, volume());
    link.encoder = EncoderMode::TwosComplement;
    let mut motion = LinkMotion::default();
    let up = motion.next_position(&link, &cc(20, 2), 0.5).unwrap();
    assert!(close(up, 0.5 + 2.0 * LINK_RELATIVE_STEP));
    let down = motion.next_position(&link, &cc(20, 127), 0.5).unwrap();
    assert!(close(down, 0.5 - LINK_RELATIVE_STEP));
    assert!(close(
        motion.next_position(&link, &cc(20, 60), 0.99).unwrap(),
        1.0
    ));
    link.min = 0.2;
    link.max = 0.4;
    assert!(close(
        motion.next_position(&link, &cc(20, 127), 0.2).unwrap(),
        0.2
    ));
    link.encoder = EncoderMode::BinaryOffset;
    assert!(motion.next_position(&link, &cc(20, 64), 0.3).is_none());
}

#[test]
fn pickup_waits_until_the_control_reaches_the_value() {
    let mut link = ControllerLink::cc(7, volume());
    link.pickup = true;
    let mut motion = LinkMotion::default();
    // The value sits at 0.5; the knob starts low and is ignored.
    assert!(motion.next_position(&link, &cc(7, 10), 0.5).is_none());
    assert!(motion.next_position(&link, &cc(7, 40), 0.5).is_none());
    // Jumping past the value catches it.
    let caught = motion.next_position(&link, &cc(7, 70), 0.5).unwrap();
    assert!(close(caught, 70.0 / 127.0));
    // Engaged now: every move follows.
    let next = motion.next_position(&link, &cc(7, 20), caught).unwrap();
    assert!(close(next, 20.0 / 127.0));
    // The mouse moves the value away: the control lets go again.
    assert!(motion.next_position(&link, &cc(7, 22), 0.9).is_none());
    // Coming near catches it.
    assert!(motion.next_position(&link, &cc(7, 114), 0.9).is_some());

    // Without pickup every move jumps.
    link.pickup = false;
    let mut motion = LinkMotion::default();
    assert!(motion.next_position(&link, &cc(7, 0), 0.9).is_some());
}

#[test]
fn buttons_press_on_the_rising_edge() {
    let mut motion = LinkMotion::default();
    assert!(motion.pressed(&cc(1, 127)));
    assert!(!motion.pressed(&cc(1, 127)), "held");
    assert!(!motion.pressed(&cc(1, 0)));
    assert!(motion.pressed(&cc(1, 100)));
    let note = |value| ControlInput {
        channel: 0,
        source: LinkSource::Note,
        number: 36,
        value,
    };
    let mut motion = LinkMotion::default();
    assert!(motion.pressed(&note(10)), "any velocity");
    assert!(!motion.pressed(&note(0)));
}

#[test]
fn links_hear_their_own_source_and_channel() {
    let mut link = ControllerLink::cc(7, volume());
    assert!(link.hears(&cc(7, 1)));
    assert!(!link.hears(&cc(8, 1)));
    link.midi_channel = Some(2);
    assert!(!link.hears(&cc(7, 1)));
    link.source = LinkSource::Note;
    let note = ControlInput {
        channel: 2,
        source: LinkSource::Note,
        number: 7,
        value: 100,
    };
    assert!(link.hears(&note));
    assert!(!link.matches(2, 7), "a note link is not a cc link");
    link.source = LinkSource::PitchBend;
    link.cc = 0;
    let bend = ControlInput {
        source: LinkSource::PitchBend,
        number: 0,
        ..note
    };
    assert!(link.hears(&bend));
}

#[test]
fn project_links_override_global_links_on_the_same_control() {
    let tempo = ControllerLink::cc(7, AutomationTarget::Tempo);
    let pan = ControllerLink::cc(
        7,
        AutomationTarget::MixerTrack {
            track: MixerTrackIndex(0),
            param: MixerAutomation::Pan,
        },
    );
    let other = ControllerLink::cc(8, AutomationTarget::Tempo);
    let input = cc(7, 64);
    let (own, global) = ([tempo], [pan, other]);
    let both: Vec<_> = active_links(&own, &global, &input).collect();
    assert_eq!(both, vec![&tempo]);
    let only: Vec<_> = active_links(&[], &global, &input).collect();
    assert_eq!(only, vec![&pan]);
}

#[test]
fn invalid_settings_are_caught() {
    let good = ControllerLink::cc(7, volume());
    assert!(good.is_valid());
    for bad in [
        ControllerLink { cc: 128, ..good },
        ControllerLink {
            midi_channel: Some(16),
            ..good
        },
        ControllerLink { min: -0.1, ..good },
        ControllerLink {
            max: f32::NAN,
            ..good
        },
        ControllerLink {
            source: LinkSource::Note,
            encoder: EncoderMode::BinaryOffset,
            ..good
        },
        ControllerLink {
            source: LinkSource::PitchBend,
            cc: 3,
            ..good
        },
    ] {
        assert!(!bad.is_valid(), "{bad:?}");
    }
}

#[test]
fn learning_fills_the_draft_from_the_moved_control() {
    let mut learn = LearnState::default();
    assert_eq!(
        learn.accept().unwrap_err(),
        LearnError::NotListening,
        "idle"
    );
    assert!(!learn.feed(&cc(1, 1)), "idle ignores input");

    learn.arm(volume());
    assert_eq!(learn.accept().unwrap_err(), LearnError::NothingDetected);
    learn.update(|draft| {
        draft.pickup = true;
        draft.curve = LinkCurve::Log;
        draft.encoder = EncoderMode::TwosComplement;
    });
    let release = ControlInput {
        channel: 4,
        source: LinkSource::Note,
        number: 60,
        value: 0,
    };
    assert!(!learn.feed(&release), "a note off does not detect");
    assert!(learn.feed(&ControlInput {
        channel: 4,
        source: LinkSource::Cc,
        number: 74,
        value: 30,
    }));
    // A later message replaces the detected control.
    assert!(learn.feed(&ControlInput {
        channel: 5,
        source: LinkSource::Cc,
        number: 75,
        value: 31,
    }));
    let link = learn.accept().unwrap();
    assert_eq!(link.cc, 75);
    assert_eq!(link.midi_channel, Some(5));
    assert!(link.pickup);
    assert_eq!(link.curve, LinkCurve::Log);
    assert_eq!(link.encoder, EncoderMode::TwosComplement);
    assert_eq!(learn, LearnState::Idle);

    // Pitch bend drops a relative mode and keeps number 0.
    learn.arm(volume());
    learn.update(|draft| draft.encoder = EncoderMode::BinaryOffset);
    learn.feed(&ControlInput {
        channel: 0,
        source: LinkSource::PitchBend,
        number: 9,
        value: 8192,
    });
    let link = learn.accept().unwrap();
    assert_eq!(
        (link.source, link.cc, link.encoder),
        (LinkSource::PitchBend, 0, EncoderMode::Absolute)
    );

    // Auto detect off: input is ignored, a typed control can be accepted.
    learn.arm(volume());
    learn.set_auto_detect(false);
    assert!(!learn.feed(&cc(1, 1)));
    learn.update(|draft| draft.cc = 12);
    learn.choose();
    assert_eq!(learn.accept().unwrap().cc, 12);

    // Editing keeps the link and cancel drops it.
    learn.edit(link);
    assert_eq!(learn.draft(), Some(&link));
    learn.cancel();
    assert_eq!(learn.draft(), None);
}

#[test]
fn old_links_load_and_plain_links_save_as_before() {
    let old = r#"{"midi_channel":2,"cc":10,"target":{"MixerTrack":{"track":1,"param":"Pan"}}}"#;
    let link: ControllerLink = serde_json::from_str(old).unwrap();
    assert_eq!(link.min, 0.0);
    assert_eq!(link.max, 1.0);
    assert_eq!(link.source, LinkSource::Cc);
    assert!(!link.pickup);
    assert_eq!(serde_json::to_string(&link).unwrap(), old);
    let tempo: ControllerLink = serde_json::from_str(r#"{"cc":1,"target":"Tempo"}"#).unwrap();
    assert_eq!(tempo.target, LinkTarget::Value(AutomationTarget::Tempo));

    let full = ControllerLink {
        midi_channel: None,
        cc: 0,
        target: LinkTarget::Action(LinkAction::MixerSend {
            track: MixerTrackIndex(1),
            to: MixerTrackIndex(2),
        }),
        source: LinkSource::PitchBend,
        min: 0.1,
        max: 0.9,
        curve: LinkCurve::InvertedLog,
        pickup: true,
        encoder: EncoderMode::Absolute,
    };
    let text = serde_json::to_string(&full).unwrap();
    assert_eq!(serde_json::from_str::<ControllerLink>(&text).unwrap(), full);
    let play = ControllerLink::cc(
        5,
        LinkTarget::Action(LinkAction::Transport(TransportControl::Play)),
    );
    let text = serde_json::to_string(&play).unwrap();
    assert_eq!(serde_json::from_str::<ControllerLink>(&text).unwrap(), play);
    assert_eq!(play.target.transport(), Some(TransportControl::Play));
}

#[test]
fn with_link_replaces_the_same_control() {
    let a = ControllerLink::cc(7, AutomationTarget::Tempo);
    let b = ControllerLink::cc(7, volume());
    let note = ControllerLink {
        source: LinkSource::Note,
        ..a
    };
    let links = with_link(&[a, note], b);
    assert_eq!(links, vec![note, b]);
}
