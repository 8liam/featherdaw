use super::*;
use crate::automation::{AutomationTarget, MixerAutomation};
use crate::config::{MAX_FORMULA_BYTES, MAX_FORMULA_STACK};
use crate::ids::{ControllerId, MixerTrackIndex};

fn eval(text: &str) -> f64 {
    let inputs = FormulaInputs {
        a: 0.25,
        b: 0.5,
        c: 0.75,
        time: 2.0,
        beat: 3.0,
    };
    parse_formula(text)
        .map_err(|error| format!("{text}: {error}"))
        .unwrap()
        .eval(&inputs)
}

#[test]
fn formula_precedence_and_associativity() {
    assert_eq!(eval("1 + 2 * 3"), 7.0);
    assert_eq!(eval("(1 + 2) * 3"), 9.0);
    assert_eq!(eval("10 - 4 - 3"), 3.0);
    assert_eq!(eval("2 ^ 3 ^ 2"), 512.0);
    assert_eq!(eval("-2 ^ 2"), -4.0);
    assert_eq!(eval("2 * -3"), -6.0);
    assert_eq!(eval("7 % 3"), 1.0);
    assert_eq!(eval("-1 % 4"), 3.0);
    assert_eq!(eval("8 / 2 / 2"), 2.0);
    assert_eq!(eval("1.5e1 + .5"), 15.5);
}

#[test]
fn formula_inputs_constants_and_functions() {
    assert_eq!(eval("a + b + c"), 1.5);
    assert_eq!(eval("time * beat"), 6.0);
    assert!((eval("sin(pi / 2)") - 1.0).abs() < 1e-12);
    assert_eq!(eval("min(a, b) + max(b, c)"), 1.0);
    assert_eq!(eval("clamp(5, 1, 0)"), 1.0);
    assert_eq!(eval("frac(-0.25)"), 0.75);
    assert_eq!(eval("pow(2, 10)"), 1024.0);
    assert_eq!(eval("abs(-3) + floor(1.7) + ceil(1.2) + sqrt(4)"), 8.0);
    assert!(eval("0 / 0").is_nan());
    assert_eq!(formula_output(eval("0 / 0")), 0.0);
    assert_eq!(formula_output(eval("1 / 0")), 0.0);
    assert_eq!(formula_output(2.0), 1.0);
    assert_eq!(formula_output(-2.0), 0.0);
}

#[test]
fn formula_errors_name_the_problem_and_place() {
    let error = |text: &str| parse_formula(text).unwrap_err();
    assert_eq!(error(""), FormulaError::Empty);
    assert_eq!(error("  "), FormulaError::Empty);
    assert_eq!(
        error("1 +"),
        FormulaError::Unexpected {
            at: 3,
            found: "end of formula".to_owned()
        }
    );
    assert_eq!(
        error("a $ b"),
        FormulaError::UnexpectedChar { at: 2, found: '$' }
    );
    assert_eq!(
        error("2 * foo"),
        FormulaError::UnknownName {
            at: 4,
            name: "foo".to_owned()
        }
    );
    assert_eq!(
        error("min(1)"),
        FormulaError::Arity {
            name: "min".to_owned(),
            expected: 2,
            found: 1
        }
    );
    assert!(matches!(error("(1 + 2"), FormulaError::Unexpected { .. }));
    assert!(matches!(error("1 2"), FormulaError::Unexpected { .. }));
    assert!(matches!(error("sin 1"), FormulaError::Unexpected { .. }));
    assert_eq!(error("1..2"), FormulaError::BadNumber { at: 0 });
    assert_eq!(
        error(&"1+".repeat(MAX_FORMULA_BYTES)),
        FormulaError::TooLong
    );
    assert_eq!(error(&"(".repeat(40)), FormulaError::TooComplex);
    // Right-nested sums need one stack slot per level.
    let deep = (0..=MAX_FORMULA_STACK).map(|_| "1+(").collect::<String>()
        + "1"
        + &")".repeat(MAX_FORMULA_STACK + 1);
    assert_eq!(error(&deep), FormulaError::TooComplex);
}

#[test]
fn lfo_shapes_cover_the_cycle() {
    let at = |shape, phase| lfo_wave(shape, phase);
    assert!(at(LfoShape::Sine, 0.0).abs() < 1e-6);
    assert!((at(LfoShape::Sine, 0.25) - 1.0).abs() < 1e-6);
    assert!((at(LfoShape::Sine, 0.75) + 1.0).abs() < 1e-6);
    assert_eq!(at(LfoShape::Triangle, 0.0), -1.0);
    assert_eq!(at(LfoShape::Triangle, 0.5), 1.0);
    assert_eq!(at(LfoShape::Saw, 0.0), -1.0);
    assert_eq!(at(LfoShape::Saw, 0.5), 0.0);
    assert_eq!(at(LfoShape::Square, 0.25), 1.0);
    assert_eq!(at(LfoShape::Square, 0.75), -1.0);
    // Only the fraction of the phase counts.
    assert_eq!(at(LfoShape::Saw, 3.5), at(LfoShape::Saw, 0.5));
    assert_eq!(at(LfoShape::Saw, -0.5), at(LfoShape::Saw, 0.5));
}

#[test]
fn links_map_outputs_between_min_and_max_along_their_curve() {
    let link = TargetLink {
        min: 0.2,
        max: 0.6,
        ..TargetLink::full(AutomationTarget::Tempo)
    };
    assert!((link.knob(0.0) - 0.2).abs() < 1e-6);
    assert!((link.knob(1.0) - 0.6).abs() < 1e-6);
    assert!((link.knob(0.5) - 0.4).abs() < 1e-6);
    let inverted = TargetLink {
        min: 1.0,
        max: 0.0,
        ..link
    };
    assert!((inverted.knob(0.25) - 0.75).abs() < 1e-6);
    let bent = TargetLink { curve: 1.0, ..link };
    assert!(bent.knob(0.5) < link.knob(0.5));
}

#[test]
fn old_peak_controllers_load_with_full_range_links() {
    let old = r#"{
        "id": 7, "name": "Peak", "source": 1, "base": 0.1, "volume": -0.5,
        "tension": 0.0, "attack_ms": 5.0, "release_ms": 150.0,
        "targets": [{"MixerTrack": {"track": 3, "param": "Volume"}}, "Tempo"]
    }"#;
    let controller: Controller = serde_json::from_str(old).unwrap();
    assert_eq!(controller.id, ControllerId(7));
    let peak = controller.as_peak().unwrap();
    assert_eq!(
        (peak.source, peak.base, peak.volume),
        (MixerTrackIndex(1), 0.1, -0.5)
    );
    assert!(peak.lfo.is_off());
    assert_eq!(
        controller.targets,
        vec![
            TargetLink::full(AutomationTarget::MixerTrack {
                track: MixerTrackIndex(3),
                param: MixerAutomation::Volume,
            }),
            TargetLink::full(AutomationTarget::Tempo),
        ]
    );
    // Saved again, it round-trips in the new form.
    let saved = serde_json::to_string(&controller).unwrap();
    assert!(saved.contains("\"kind\""), "{saved}");
    let back: Controller = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, controller);
}

#[test]
fn every_kind_round_trips_and_checks_its_settings() {
    let channel = crate::ids::ChannelId(3);
    let kinds = [
        ControllerKind::Peak(PeakSettings::new(MixerTrackIndex(2))),
        ControllerKind::Envelope(EnvelopeSettings::new(channel)),
        ControllerKind::Keyboard(KeyboardSettings::new(channel)),
        ControllerKind::Formula(FormulaSettings::default()),
        ControllerKind::Xy(XySettings::default()),
    ];
    for kind in kinds {
        assert!(kind.is_valid(), "{kind:?}");
        let mut controller = Controller::new(ControllerId(1), "C", kind);
        controller.targets.push(TargetLink {
            output: controller.kind.tag().outputs() - 1,
            curve: -0.5,
            ..TargetLink::full(AutomationTarget::Tempo)
        });
        assert!(targets_valid(controller.kind.tag(), &controller.targets));
        let json = serde_json::to_string(&controller).unwrap();
        let back: Controller = serde_json::from_str(&json).unwrap();
        assert_eq!(back, controller);
    }
    let mut envelope = EnvelopeSettings::new(channel);
    envelope.sustain = Some(9);
    assert!(!envelope.is_valid());
    envelope.sustain = None;
    envelope.points.swap(0, 1);
    assert!(!envelope.is_valid());
    let keyboard = KeyboardSettings {
        key_low: 60,
        key_high: 60,
        channel,
    };
    assert!(!ControllerKind::Keyboard(keyboard).is_valid());
}
