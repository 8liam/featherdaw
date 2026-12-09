use super::*;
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
