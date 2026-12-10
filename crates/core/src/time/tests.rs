use super::*;

const FOUR_FOUR: TimeSignature = TimeSignature {
    numerator: 4,
    denominator: 4,
};

#[test]
fn grid_lengths() {
    assert_eq!(ticks_per_step(), Tick(24));
    assert_eq!(ticks_per_beat(), Tick(96));
    assert_eq!(ticks_per_bar(FOUR_FOUR), Tick(384));
    let six_eight = TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!(ticks_per_bar(six_eight), Tick(288));
}

#[test]
fn conversions_round_trip() {
    assert_eq!(tick_to_step(step_to_tick(17)), 17);
    assert_eq!(tick_to_beat(beat_to_tick(9)), 9);
    assert_eq!(tick_to_bar(bar_to_tick(3, FOUR_FOUR), FOUR_FOUR), 3);
}

#[test]
fn snap_rounding_modes() {
    let snap = |tick, round| snap_tick(Tick(tick), Snap::Step, FOUR_FOUR, round).0;
    assert_eq!(snap(25, SnapRound::Floor), 24);
    assert_eq!(snap(35, SnapRound::Nearest), 24);
    assert_eq!(snap(36, SnapRound::Nearest), 48);
    assert_eq!(snap(25, SnapRound::Ceil), 48);
    assert_eq!(snap(48, SnapRound::Ceil), 48);
}

#[test]
fn snap_grids() {
    let floor = |snap| snap_tick(Tick(500), snap, FOUR_FOUR, SnapRound::Floor).0;
    assert_eq!(floor(Snap::None), 500);
    assert_eq!(floor(Snap::Line), 480);
    assert_eq!(floor(Snap::QuarterStep), 498);
    assert_eq!(floor(Snap::HalfStep), 492);
    assert_eq!(floor(Snap::Step), 480);
    assert_eq!(floor(Snap::Beat), 480);
    assert_eq!(floor(Snap::Bar), 384);
}

const SIX_EIGHT: TimeSignature = TimeSignature {
    numerator: 6,
    denominator: 8,
};

#[test]
fn signature_beats_bars_and_positions() {
    assert_eq!(ticks_per_signature_beat(FOUR_FOUR), Tick(96));
    assert_eq!(ticks_per_signature_beat(SIX_EIGHT), Tick(48));
    let seven_four = TimeSignature {
        numerator: 7,
        denominator: 4,
    };
    assert_eq!(ticks_per_bar(seven_four), Tick(672));
    let position = tick_to_bar_beat(Tick(288 * 2 + 48 * 5 + 7), SIX_EIGHT);
    assert_eq!(
        position,
        BarBeat {
            bar: 2,
            beat: 5,
            tick: 7
        }
    );
    assert_eq!(bar_beat_to_tick(position, SIX_EIGHT), Tick(823));
    assert!(is_downbeat(Tick(576), SIX_EIGHT));
    assert!(!is_downbeat(Tick(384), SIX_EIGHT));
}

#[test]
fn signature_validity() {
    assert!(FOUR_FOUR.is_valid() && SIX_EIGHT.is_valid());
    for (numerator, denominator) in [(0, 4), (4, 0), (4, 6), (4, 64), (33, 4)] {
        let signature = TimeSignature {
            numerator,
            denominator,
        };
        assert!(!signature.is_valid(), "{numerator}/{denominator}");
    }
}

#[test]
fn frames_per_tick_at_120_bpm() {
    assert!((frames_per_tick(48_000, Bpm(120.0)) - 250.0).abs() < 1e-9);
    assert!(frames_per_tick(48_000, Bpm(0.0)).is_finite());
}

mod tempo_map {
    use std::sync::Arc;

    use crate::audio::{RenderAutomation, RenderAutomationSpan, RenderAutomationTarget};
    use crate::automation::{AutomationPoint, AutomationScale, CurveShape};
    use crate::time::{Bpm, TempoMap, Tick};

    /// 60 to 180 BPM over ticks 384 to 768, then 180 held.
    fn ramp() -> RenderAutomation {
        let point = |time, value| AutomationPoint {
            time: Tick(time),
            value,
            shape: CurveShape::Single,
            tension: 0.0,
        };
        RenderAutomation {
            target: RenderAutomationTarget::Tempo,
            scale: AutomationScale::Linear {
                min: 60.0,
                max: 180.0,
            },
            spans: vec![RenderAutomationSpan {
                start: Tick(384),
                end: Tick(768),
                offset: Tick::ZERO,
                points: Arc::from(vec![point(0, 0.0), point(384, 1.0)]),
            }],
        }
    }

    #[test]
    fn a_constant_tempo_is_linear() {
        let map = TempoMap::constant(Bpm(120.0));
        assert!(!map.is_automated());
        assert!((map.seconds_at(96.0) - 0.5).abs() < 1e-12);
        assert!((map.tick_at(2.0) - 384.0).abs() < 1e-9);
        assert_eq!(TempoMap::new(Bpm(120.0), None), map);
    }

    #[test]
    fn a_tempo_ramp_integrates_and_inverts() {
        let map = TempoMap::new(Bpm(120.0), Some(&ramp()));
        assert!(map.is_automated());
        // Four beats at the base tempo before the ramp.
        assert!((map.seconds_at(384.0) - 2.0).abs() < 1e-9);
        // A linear ramp from 60 to 180 BPM over four beats lasts
        // 4 * 60 / (180 - 60) * ln(180 / 60) seconds.
        let ramp_seconds = 2.0 * 3.0_f64.ln();
        let end = map.seconds_at(768.0);
        assert!((end - 2.0 - ramp_seconds).abs() < 1e-3, "{end}");
        // After the clip the last value holds: one beat at 180 BPM.
        assert!((map.seconds_at(864.0) - end - 1.0 / 3.0).abs() < 1e-3);
        for tick in [0.0, 200.0, 384.0, 500.5, 767.0, 900.0, 5_000.0] {
            let back = map.tick_at(map.seconds_at(tick));
            assert!((back - tick).abs() < 1e-6, "{tick} -> {back}");
        }
        assert_eq!(map.tempo_at(100.0), Bpm(120.0));
        assert!((map.tempo_at(576.0).0 - 120.0).abs() < 1.0);
        assert!((map.tempo_at(2_000.0).0 - 180.0).abs() < 1e-9);
    }
}
