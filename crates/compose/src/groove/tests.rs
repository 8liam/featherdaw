use super::*;
use crate::feel::STEPS_PER_BAR;
use crate::genre::Genre;
use crate::note::ComposedNote;

fn lane(groove: &Groove, voice: DrumLane) -> &LaneSteps {
    groove.lanes.iter().find(|l| l.lane == voice).unwrap()
}

fn mean(values: &[f32]) -> f32 {
    values.iter().sum::<f32>() / values.len().max(1) as f32
}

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
        ratchets: Vec::new(),
    };
    let starts: Vec<u64> = lane_notes(&lane, 1.0).iter().map(|n| n.start.0).collect();
    assert_eq!(starts, [0, 36]);
}

#[test]
fn velocities_have_accents_not_flat_hits() {
    for genre in Genre::ALL {
        let groove = groove(genre, 64).unwrap();
        for lane in &groove.lanes {
            let hits: Vec<f32> = lane
                .velocities
                .iter()
                .copied()
                .filter(|v| *v > 0.0)
                .collect();
            assert!(
                hits.iter().all(|v| *v < 1.0),
                "{genre:?} {:?} has a flat 1.0",
                lane.lane
            );
        }
        let all: Vec<f32> = groove
            .lanes
            .iter()
            .flat_map(|l| l.velocities.iter().copied().filter(|v| *v > 0.0))
            .collect();
        let average = mean(&all);
        let variance = mean(
            &all.iter()
                .map(|v| (v - average).powi(2))
                .collect::<Vec<_>>(),
        );
        assert!(variance > 0.004, "{genre:?} velocity variance {variance}");
    }
    let hats = groove(Genre::Trap, 16).unwrap();
    let hat = &lane(&hats, DrumLane::ClosedHat).velocities;
    let downbeats: Vec<f32> = [0, 8].iter().map(|s| hat[*s]).collect();
    let offbeats: Vec<f32> = [2, 6, 10].iter().map(|s| hat[*s]).collect();
    assert!(mean(&downbeats) > mean(&offbeats));
}

#[test]
fn variants_differ_and_seed_picks_one() {
    let mut request = GrooveRequest::new(Genre::House, 32);
    request.variant = Some(0);
    let first = build_groove(&request).unwrap();
    request.variant = Some(1);
    let second = build_groove(&request).unwrap();
    assert_eq!((first.variant, second.variant), (0, 1));
    assert_ne!(first.lanes, second.lanes);
    let mut seeded = GrooveRequest::new(Genre::House, 32);
    seeded.seed = 1;
    assert_eq!(build_groove(&seeded).unwrap().variant, 1);
}

#[test]
fn open_hats_choke_closed_hats_and_ghosts_exist() {
    for genre in Genre::ALL {
        let groove = groove(genre, 32).unwrap();
        let open = groove.lanes.iter().find(|l| l.lane == DrumLane::OpenHat);
        let closed = groove.lanes.iter().find(|l| l.lane == DrumLane::ClosedHat);
        if let (Some(open), Some(closed)) = (open, closed) {
            for (o, c) in open.velocities.iter().zip(&closed.velocities) {
                assert!(!(*o > 0.0 && *c > 0.0), "{genre:?} plays both hats at once");
            }
        }
    }
    let lofi = groove(Genre::Lofi, 16).unwrap();
    let snare = &lane(&lofi, DrumLane::Snare).velocities;
    assert!(
        snare[7] > 0.0 && snare[7] < snare[4] * 0.6,
        "ghost before the backbeat"
    );
}

#[test]
fn fills_land_on_bars_four_and_eight() {
    for genre in Genre::ALL {
        let groove = groove(genre, 8 * STEPS_PER_BAR).unwrap();
        assert_eq!(groove.fill_bars, [3, 7], "{genre:?}");
        let plain = build_groove(&GrooveRequest {
            fills: Some(false),
            ..GrooveRequest::new(genre, 8 * STEPS_PER_BAR)
        })
        .unwrap();
        assert!(plain.fill_bars.is_empty());
        let span = |bar: u32, len: u32| {
            let end = ((bar + 1) * STEPS_PER_BAR) as usize;
            end - len as usize..end
        };
        let changed = |bar: u32, len: u32| {
            groove
                .lanes
                .iter()
                .zip(&plain.lanes)
                .any(|(a, b)| a.velocities[span(bar, len)] != b.velocities[span(bar, len)])
        };
        assert!(changed(3, 4), "{genre:?} has no fill in bar 4");
        assert!(changed(7, 8), "{genre:?} has no fill in bar 8");
        let others = groove
            .lanes
            .iter()
            .zip(&plain.lanes)
            .all(|(a, b)| a.velocities[..3 * 16] == b.velocities[..3 * 16]);
        assert!(others, "{genre:?} changed bars before the first fill");
    }
    assert!(groove(Genre::Pop, 16).unwrap().fill_bars.is_empty());
}

#[test]
fn trap_and_drill_roll_their_hats() {
    for genre in [Genre::Trap, Genre::Drill] {
        let groove = groove(genre, 64).unwrap();
        let hat = lane(&groove, DrumLane::ClosedHat);
        assert!(hat.ratchets.iter().any(|r| *r >= 2), "{genre:?}");
        let notes = lane_notes(hat, groove.swing);
        let plain = hat.velocities.iter().filter(|v| **v > 0.0).count();
        assert!(notes.len() > plain);
        assert!(notes.windows(2).all(|p| p[0].start < p[1].start));
        assert!(notes.iter().all(|n| n.length.0 >= 1));
    }
    let house = groove(Genre::House, 64).unwrap();
    assert!(house.lanes.iter().all(|l| l.ratchets.is_empty()));
}

#[test]
fn crash_opens_and_follows_long_fills() {
    let request = GrooveRequest {
        crash: true,
        ..GrooveRequest::new(Genre::Pop, 16 * STEPS_PER_BAR)
    };
    let built = build_groove(&request).unwrap();
    let crash = lane(&built, DrumLane::Crash);
    let hits: Vec<usize> = (0..crash.velocities.len())
        .filter(|i| crash.velocities[*i] > 0.0)
        .collect();
    assert_eq!(hits, [0, 8 * 16]);
    assert!(
        built
            .lanes
            .last()
            .is_some_and(|l| l.lane == DrumLane::Crash)
    );
    assert!(
        groove(Genre::Pop, 64)
            .unwrap()
            .lanes
            .iter()
            .all(|l| l.lane != DrumLane::Crash)
    );
}

#[test]
fn explicit_grid_is_followed() {
    let kick = [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let snare = [
        0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
    ];
    let request = GrooveRequest {
        grid: vec![
            GridLane {
                lane: DrumLane::Kick,
                steps: kick.to_vec(),
            },
            GridLane {
                lane: DrumLane::Snare,
                steps: snare.to_vec(),
            },
        ],
        swing: Some(0.25),
        fills: Some(false),
        ..GrooveRequest::new(Genre::House, 32)
    };
    let groove = build_groove(&request).unwrap();
    assert_eq!(groove.swing, 0.25);
    for (voice, grid) in [(DrumLane::Kick, kick), (DrumLane::Snare, snare)] {
        let played: Vec<bool> = lane(&groove, voice)
            .velocities
            .iter()
            .map(|v| *v > 0.0)
            .collect();
        let wanted: Vec<bool> = grid.iter().cycle().take(32).map(|p| *p >= 1.0).collect();
        assert_eq!(played, wanted, "{voice:?}");
    }
    assert!(
        groove.lanes.iter().any(|l| l.lane == DrumLane::Clap),
        "genre lanes stay"
    );

    let half = GrooveRequest {
        grid: vec![GridLane {
            lane: DrumLane::ClosedHat,
            steps: vec![0.5; 16],
        }],
        seed: 4,
        ..GrooveRequest::new(Genre::Techno, 64 * 16)
    };
    let drawn = build_groove(&half).unwrap();
    let share = lane(&drawn, DrumLane::ClosedHat)
        .velocities
        .iter()
        .filter(|v| **v > 0.0)
        .count() as f32
        / (64.0 * 16.0);
    assert!((0.35..0.65).contains(&share), "{share}");
    assert_eq!(build_groove(&half), build_groove(&half));

    let bad = GrooveRequest {
        grid: vec![GridLane {
            lane: DrumLane::Kick,
            steps: vec![1.5],
        }],
        ..GrooveRequest::new(Genre::House, 16)
    };
    assert!(build_groove(&bad).is_err());
    let empty = GrooveRequest {
        grid: vec![GridLane {
            lane: DrumLane::Kick,
            steps: Vec::new(),
        }],
        ..GrooveRequest::new(Genre::House, 16)
    };
    assert!(build_groove(&empty).is_err());
    let swing = GrooveRequest {
        swing: Some(2.0),
        ..GrooveRequest::new(Genre::House, 16)
    };
    assert!(build_groove(&swing).is_err());
}

#[test]
fn humanize_is_seeded_clamped_and_keeps_ends() {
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
    assert_ne!(first, humanize(&notes, amount.salted(1)));
    assert!(first.iter().all(|n| (0.0..=1.0).contains(&n.velocity)));
    assert!(first.windows(2).all(|pair| pair[0].start <= pair[1].start));
    let mut ends: Vec<u64> = notes.iter().map(|n| n.start.0 + n.length.0).collect();
    let mut loose: Vec<u64> = first.iter().map(|n| n.start.0 + n.length.0).collect();
    ends.sort_unstable();
    loose.sort_unstable();
    assert_eq!(ends, loose);
    assert_eq!(humanize(&notes, Humanize::OFF), notes);
}

/// Average steps with a hit per bar, across every lane.
fn hits_per_bar(groove: &Groove) -> f32 {
    let hits = groove
        .lanes
        .iter()
        .flat_map(|lane| lane.velocities.iter())
        .filter(|v| **v > 0.0)
        .count();
    hits as f32 / (groove.steps / STEPS_PER_BAR) as f32
}

#[test]
fn jerk_drums_are_sparse() {
    for genre in [Genre::Jerk, Genre::UkJerk] {
        for variant in 0..2 {
            for seed in 0..4 {
                let groove = build_groove(&GrooveRequest {
                    variant: Some(variant),
                    seed,
                    ..GrooveRequest::new(genre, 8 * STEPS_PER_BAR)
                })
                .unwrap();
                let density = hits_per_bar(&groove);
                assert!(
                    (6.0..=10.0).contains(&density),
                    "{genre:?} variant {variant} has {density} hits per bar"
                );
            }
        }
    }
    for genre in [Genre::Trap, Genre::Drill] {
        assert!(hits_per_bar(&groove(genre, 8 * STEPS_PER_BAR).unwrap()) > 10.0);
    }
}

#[test]
fn jerk_places_snare_hats_and_ghosts() {
    for variant in 0..2 {
        let groove = build_groove(&GrooveRequest {
            variant: Some(variant),
            fills: Some(false),
            ..GrooveRequest::new(Genre::Jerk, 2 * STEPS_PER_BAR)
        })
        .unwrap();
        let snare = &lane(&groove, DrumLane::Snare).velocities;
        let open = &lane(&groove, DrumLane::OpenHat).velocities;
        let closed = &lane(&groove, DrumLane::ClosedHat).velocities;
        for bar in 0..2 {
            let at = |step: usize| bar * 16 + step;
            assert!(snare[at(8)] > 0.0, "snare on beat 3");
            assert!(snare[at(0)] == 0.0 && snare[at(4)] == 0.0 && snare[at(12)] == 0.0);
            assert!(
                open[at(0)] > 0.0 && open[at(8)] > 0.0,
                "open hat on 1 and 3"
            );
            let closed_hits = (0..16).filter(|s| closed[at(*s)] > 0.0).count();
            assert_eq!(closed_hits, 2);
        }
        assert_eq!(snare[15], 0.0);
        assert!(
            snare[31] > 0.0 && snare[31] < snare[24],
            "ghost before the one"
        );
        let rims = lane(&groove, DrumLane::Perc);
        assert!(
            rims.velocities
                .iter()
                .enumerate()
                .all(|(step, v)| *v == 0.0 || step % 2 == 0 && step % 4 != 0),
            "rims only on off-beats"
        );
    }
    let long = groove(Genre::Jerk, 8 * STEPS_PER_BAR).unwrap();
    let cut = 7 * 16 + 8..8 * 16 - 1;
    assert!(
        long.lanes
            .iter()
            .all(|lane| lane.velocities[cut.clone()].iter().all(|v| *v == 0.0)),
        "the 8-bar fill is a half-bar drum cut"
    );
    let stutter = (0..8).any(|seed| {
        let groove = build_groove(&GrooveRequest {
            seed,
            ..GrooveRequest::new(Genre::Jerk, 8 * STEPS_PER_BAR)
        })
        .unwrap();
        lane(&groove, DrumLane::ClosedHat).ratchets.contains(&3)
    });
    assert!(stutter, "jerk hats stutter in threes now and then");
}

#[test]
fn underground_genres_keep_their_feel() {
    let jersey = groove(Genre::JerseyClub, 16).unwrap();
    let kicks = lane(&jersey, DrumLane::Kick)
        .velocities
        .iter()
        .filter(|v| **v > 0.0)
        .count();
    assert_eq!(kicks, 5, "jersey club five-kick bounce");
    for genre in [Genre::Plugg, Genre::Rage] {
        let groove = groove(genre, 16).unwrap();
        let snare = &lane(&groove, DrumLane::Snare).velocities;
        assert!(
            snare[8] > 0.0 && snare[4] == 0.0,
            "{genre:?} half-time snare"
        );
    }
    let rage = groove(Genre::Rage, 16).unwrap();
    let hats = lane(&rage, DrumLane::ClosedHat)
        .velocities
        .iter()
        .filter(|v| **v > 0.0)
        .count();
    assert!(hats <= 4, "rage hats stay sparse");
    assert!(groove(Genre::Pluggnb, 16).unwrap().swing > 0.0);
}

/// Notes per bar of the written groove, humanized as `write_drum_groove`
/// writes it. Each note counts in the bar of its nearest step, so a
/// downbeat humanized a tick early still counts in its own bar.
fn notes_per_bar(groove: &Groove, seed: u64) -> Vec<u32> {
    let step = studio_core::time::ticks_per_step().0;
    let mut bars = vec![0; (groove.steps / STEPS_PER_BAR) as usize];
    for (_, notes) in groove_notes(groove, None, seed) {
        for note in notes {
            let nearest = (note.start.0 + step / 2) / step;
            if let Some(bar) = bars.get_mut((nearest / u64::from(STEPS_PER_BAR)) as usize) {
                *bar += 1;
            }
        }
    }
    bars
}

#[test]
fn jerk_never_crowds_a_bar_past_ten_notes() {
    for genre in [Genre::Jerk, Genre::UkJerk] {
        for variant in 0..2 {
            for seed in 0..64 {
                for bars in [1, 4, 8, 16] {
                    for crash in [false, true] {
                        let groove = build_groove(&GrooveRequest {
                            variant: Some(variant),
                            seed,
                            crash,
                            ..GrooveRequest::new(genre, bars * STEPS_PER_BAR)
                        })
                        .unwrap();
                        let counts = notes_per_bar(&groove, seed);
                        assert!(
                            counts.iter().all(|count| *count <= 10),
                            "{genre:?} variant {variant} seed {seed}: {counts:?}"
                        );
                        let mean = counts.iter().sum::<u32>() as f32 / counts.len() as f32;
                        assert!(
                            mean >= 6.0,
                            "{genre:?} variant {variant} seed {seed}: {counts:?}"
                        );
                    }
                }
            }
        }
    }
}
