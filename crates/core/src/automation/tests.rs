use super::*;
use crate::controller::LfoShape;
use crate::time::Tick;
use crate::{
    AutomationField, Clip, ClipSource, Edit, MixerTrackIndex, Project, apply,
    config::{AUTOMATION_TENSION_EXPONENT, TEMPO_AUTOMATION_MAX, TEMPO_AUTOMATION_MIN},
};

fn point(time: u64, value: f32, shape: CurveShape, tension: f32) -> AutomationPoint {
    AutomationPoint {
        time: Tick(time),
        value,
        shape,
        tension,
    }
}

fn two(shape: CurveShape, tension: f32) -> [AutomationPoint; 2] {
    [point(0, 0.0, shape, tension), point(100, 1.0, shape, 0.0)]
}

fn close(a: f32, b: f64) -> bool {
    (f64::from(a) - b).abs() < 1e-5
}

#[test]
fn single_curve_without_tension_is_linear() {
    let points = two(CurveShape::Single, 0.0);
    assert!(close(value_at(&points, 25.0).unwrap(), 0.25));
    assert!(close(value_at(&points, 50.0).unwrap(), 0.5));
    assert!(close(value_at(&points, 100.0).unwrap(), 1.0));
}

#[test]
fn single_curve_tension_bends_both_ways() {
    let late = value_at(&two(CurveShape::Single, 1.0), 50.0).unwrap();
    let early = value_at(&two(CurveShape::Single, -1.0), 50.0).unwrap();
    assert!(close(late, 0.5f64.powf(AUTOMATION_TENSION_EXPONENT)));
    assert!(close(early, 0.5f64.powf(1.0 / AUTOMATION_TENSION_EXPONENT)));
    assert!(late < 0.5 && early > 0.5);
    let half = value_at(&two(CurveShape::Single, 0.5), 50.0).unwrap();
    assert!(late < half && half < 0.5);
}

#[test]
fn hold_keeps_the_start_value_until_the_next_point() {
    let points = two(CurveShape::Hold, 0.0);
    assert_eq!(value_at(&points, 0.0), Some(0.0));
    assert_eq!(value_at(&points, 99.9), Some(0.0));
    assert_eq!(value_at(&points, 100.0), Some(1.0));
}

#[test]
fn smooth_eases_in_and_out_through_the_middle() {
    let points = two(CurveShape::Smooth, 0.0);
    assert!(close(value_at(&points, 50.0).unwrap(), 0.5));
    let early = value_at(&points, 10.0).unwrap();
    assert!(early < 0.1 && early > 0.0);
    let late = value_at(&points, 90.0).unwrap();
    assert!(late > 0.9 && late < 1.0);
}

#[test]
fn stairs_step_in_equal_parts() {
    // Tension -1.0 gives the fewest steps: two.
    let points = two(CurveShape::Stairs, -1.0);
    assert_eq!(value_at(&points, 10.0), Some(0.0));
    assert_eq!(value_at(&points, 49.0), Some(0.0));
    assert_eq!(value_at(&points, 51.0), Some(1.0));
    let many = two(CurveShape::Stairs, 1.0);
    let values: Vec<f32> = (0..100)
        .map(|t| value_at(&many, f64::from(t)).unwrap())
        .collect();
    let mut distinct = values.clone();
    distinct.dedup();
    assert_eq!(distinct.len(), 16);
}

#[test]
fn outside_the_points_the_nearest_value_holds() {
    let points = [
        point(10, 0.3, CurveShape::Single, 0.0),
        point(20, 0.7, CurveShape::Single, 0.0),
    ];
    assert_eq!(value_at(&points, 0.0), Some(0.3));
    assert_eq!(value_at(&points, 500.0), Some(0.7));
    assert_eq!(value_at(&[], 5.0), None);
}

#[test]
fn scales_map_both_ways() {
    let tempo = AutomationScale::Linear {
        min: TEMPO_AUTOMATION_MIN,
        max: TEMPO_AUTOMATION_MAX,
    };
    assert_eq!(tempo.to_plain(0.5), 120.0);
    assert_eq!(tempo.to_normalized(120.0), 0.5);
}

#[test]
fn removing_an_envelope_takes_its_clips_and_undo_restores_both() {
    let mut project = Project::new_default();
    let id = project.allocate_automation_id();
    let target = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(1),
        param: MixerAutomation::Volume,
    };
    let automation = Automation::flat(id, "Volume", target, 0.5, Tick(384));
    let clip = Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[0].id,
        start: Tick(0),
        length: Tick(384),
        source: ClipSource::Automation {
            automation: id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    apply(
        &mut project,
        Edit::AddAutomation {
            automation,
            index: 0,
        },
    )
    .unwrap();
    apply(&mut project, Edit::AddClips { clips: vec![clip] }).unwrap();
    let before = project.clone();
    let undo = apply(&mut project, Edit::RemoveAutomation { id }).unwrap();
    assert!(project.automation.is_empty() && project.playlist.clips.is_empty());
    apply(&mut project, undo).unwrap();
    assert_eq!(project, before);

    let unsorted = vec![
        point(50, 2.0, CurveShape::Hold, 0.0),
        point(0, 0.1, CurveShape::Single, 0.0),
    ];
    let undo = apply(
        &mut project,
        Edit::SetAutomation {
            id,
            field: AutomationField::Points(unsorted),
        },
    )
    .unwrap();
    let points = &project.automation[0].points;
    assert_eq!(points[0].time, Tick(0));
    assert_eq!(points[1].value, 1.0);
    apply(&mut project, undo).unwrap();
    assert_eq!(project, before);
}

#[test]
fn clips_need_their_envelope() {
    let mut project = Project::new_default();
    let missing = crate::AutomationId(999);
    let clip = Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[0].id,
        start: Tick(0),
        length: Tick(96),
        source: ClipSource::Automation {
            automation: missing,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    assert_eq!(
        apply(&mut project, Edit::AddClips { clips: vec![clip] }),
        Err(crate::EditError::AutomationNotFound(missing))
    );
}

#[test]
fn double_curve_is_an_s_through_the_middle() {
    let straight = two(CurveShape::DoubleCurve, 0.0);
    assert!(close(value_at(&straight, 25.0).unwrap(), 0.25));
    let s = two(CurveShape::DoubleCurve, 0.5);
    let bent = 0.5 * 0.5f64.powf(AUTOMATION_TENSION_EXPONENT.powf(0.5));
    assert!(close(value_at(&s, 25.0).unwrap(), bent));
    assert!(close(value_at(&s, 75.0).unwrap(), 1.0 - bent));
    assert!(close(value_at(&s, 50.0).unwrap(), 0.5));
}

#[test]
fn pulse_alternates_and_ends_on_the_end_value() {
    // Tension -1 gives two pulses: low, high, low, high.
    let points = two(CurveShape::Pulse, -1.0);
    let at = |time| value_at(&points, time).unwrap();
    assert_eq!(
        [at(10.0), at(30.0), at(60.0), at(80.0)],
        [0.0, 1.0, 0.0, 1.0]
    );
    assert_eq!(at(25.0), 1.0, "an edge reads the new half");
}

#[test]
fn next_change_finds_step_edges_then_points() {
    let points = two(CurveShape::Stairs, -1.0);
    assert_eq!(next_change(&points, 0.0), Some(50.0));
    assert_eq!(next_change(&points, 50.0), Some(100.0));
    assert_eq!(next_change(&points, 100.0), None);
    let pulse = two(CurveShape::Pulse, -1.0);
    assert_eq!(next_change(&pulse, 25.0), Some(50.0));
    assert_eq!(
        next_change(&two(CurveShape::Smooth, 0.0), 10.0),
        Some(100.0)
    );
    assert_eq!(next_change(&pulse[1..], -5.0), Some(100.0));
}

fn lfo(shape: LfoShape) -> LfoFill {
    LfoFill {
        shape,
        rate: 1.0,
        amplitude: 0.8,
        center: 0.5,
        phase: 0.0,
        tension: 0.0,
    }
}

#[test]
fn lfo_fills_draw_the_analytic_wave() {
    let period = f64::from(crate::config::PPQ);
    for shape in [
        LfoShape::Sine,
        LfoShape::Triangle,
        LfoShape::Square,
        LfoShape::Saw,
    ] {
        let wave = lfo(shape);
        let points = wave.points(Tick(0), Tick(4 * 96));
        // Whole half cycles of a sine, and every tick of the others, match.
        for tick in (0..4 * 96).map(f64::from) {
            let drawn = value_at(&points, tick).unwrap();
            let exact = wave.value(tick);
            let inside = tick >= period * 0.25 && tick <= period * 3.75;
            if shape != LfoShape::Sine || inside {
                assert!(
                    (drawn - exact).abs() < 1e-5,
                    "{shape:?} {tick}: {drawn} {exact}"
                );
            }
        }
    }
    let sine = lfo(LfoShape::Sine).points(Tick(0), Tick(96));
    let values: Vec<f32> = sine.iter().map(|point| point.value).collect();
    assert_eq!(values.len(), 4);
    assert!(close(values[1], 0.9) && close(values[2], 0.1));
}

#[test]
fn lfo_phase_and_tension_shift_and_bend() {
    let shifted = LfoFill {
        phase: 0.25,
        ..lfo(LfoShape::Sine)
    };
    assert!(close(shifted.value(0.0), 0.9));
    let bent = LfoFill {
        tension: 0.5,
        ..lfo(LfoShape::Sine)
    };
    let points = bent.points(Tick(0), Tick(96));
    assert!(
        points
            .iter()
            .all(|point| point.shape == CurveShape::DoubleCurve)
    );
}

#[test]
fn lfo_fill_replaces_only_its_stretch() {
    let points = [
        point(0, 0.2, CurveShape::Single, 0.0),
        point(100, 0.4, CurveShape::Single, 0.0),
        point(500, 0.6, CurveShape::Single, 0.0),
    ];
    let filled = fill_lfo(&points, Tick(96), Tick(192), &lfo(LfoShape::Square));
    assert_eq!(filled.first().unwrap().time, Tick(0));
    assert_eq!(filled.last().unwrap().time, Tick(500));
    assert!(filled.iter().all(|point| point.time != Tick(100)));
    assert!(filled.windows(2).all(|pair| pair[0].time <= pair[1].time));
}
