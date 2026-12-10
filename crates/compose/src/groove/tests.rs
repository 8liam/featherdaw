use super::*;
use crate::genre::Genre;
use crate::note::ComposedNote;

#[test]
fn step_counts_match_length() {
    for genre in Genre::ALL {
        for steps in [1, 12, 16, 64] {
            let groove = groove(genre, steps).unwrap();
            assert_eq!(groove.steps, steps);
            assert!(!groove.lanes.is_empty());
            for lane in &groove.lanes {
                assert_eq!(lane.velocities.len(), steps as usize);
                assert!(
                    lane_notes(lane, groove.swing)
                        .iter()
                        .all(|note| note.start.0 + note.length.0 <= u64::from(steps) * 24)
                );
            }
        }
    }
    assert!(groove(Genre::Pop, 0).is_err());
}

#[test]
fn swing_delays_off_steps() {
    let lane = LaneSteps {
        lane: DrumLane::ClosedHat,
        velocities: vec![0.5, 0.5],
    };
    let starts: Vec<u64> = lane_notes(&lane, 1.0).iter().map(|n| n.start.0).collect();
    assert_eq!(starts, [0, 36]);
}

#[test]
fn humanize_is_seeded_and_clamped() {
    let lane = &groove(Genre::Trap, 16).unwrap().lanes[3];
    let notes = lane_notes(lane, 0.0);
    let amount = Humanize {
        seed: 7,
        timing_ticks: 6,
        velocity: 0.5,
    };
    let first: Vec<ComposedNote> = humanize(&notes, amount);
    assert_eq!(first, humanize(&notes, amount));
    assert_ne!(first, humanize(&notes, Humanize { seed: 8, ..amount }));
    assert!(first.iter().all(|n| (0.0..=1.0).contains(&n.velocity)));
    assert!(first.windows(2).all(|pair| pair[0].start <= pair[1].start));
}
