use super::*;
use crate::genre::Genre;
use crate::melody::BassRhythm;
use studio_core::time::TimeSignature;

#[test]
fn sections_are_contiguous() {
    for genre in Genre::ALL {
        let plan = song_plan(genre, TimeSignature::default());
        let mut next = 0;
        for section in &plan.sections {
            assert_eq!(section.start.0, next);
            assert_eq!(section.length.0, u64::from(section.bars) * 384);
            assert!((0.0..=1.0).contains(&section.energy_start));
            assert!((0.0..=1.0).contains(&section.energy_end));
            assert!(!section.elements.is_empty());
            next += section.length.0;
        }
        assert_eq!(next, u64::from(plan.total_bars) * 384);
        let waltz = TimeSignature {
            numerator: 3,
            denominator: 4,
        };
        let plan = song_plan(genre, waltz);
        assert_eq!(
            plan.sections[0].length.0,
            u64::from(plan.sections[0].bars) * 288
        );
    }
}

#[test]
fn elements_enter_and_leave_sensibly() {
    for genre in Genre::ALL {
        let plan = song_plan(genre, TimeSignature::default());
        let most = plan
            .sections
            .iter()
            .map(|s| s.elements.len())
            .max()
            .unwrap();
        let first = &plan.sections[0];
        assert_eq!(first.kind, SectionKind::Intro);
        assert!(first.elements.len() < most, "{genre:?} intro is not sparse");
        assert_eq!(first.entering, first.elements);
        let mut previous: Vec<Element> = Vec::new();
        for section in &plan.sections {
            match section.kind {
                SectionKind::Break => {
                    assert!(!section.elements.contains(&Element::Drums), "{genre:?}")
                }
                SectionKind::Build => {
                    assert!(section.elements.contains(&Element::Riser), "{genre:?}")
                }
                SectionKind::Drop | SectionKind::Chorus => {
                    assert_eq!(section.elements.len(), most, "{genre:?} peak is not full");
                    assert_eq!(
                        section.crash_at_start,
                        section.elements.contains(&Element::Drums)
                    );
                }
                _ => {}
            }
            for element in &section.entering {
                assert!(section.elements.contains(element) && !previous.contains(element));
            }
            for element in &section.exiting {
                assert!(!section.elements.contains(element) && previous.contains(element));
            }
            previous = section.elements.clone();
        }
        for pair in plan.sections.windows(2) {
            let into_drums = pair[1].elements.contains(&Element::Drums);
            let has_drums = pair[0].elements.contains(&Element::Drums);
            assert_eq!(pair[0].fill_at_end, has_drums && into_drums, "{genre:?}");
        }
        assert!(!plan.sections.last().unwrap().fill_at_end);
    }
}

#[test]
fn energy_curve_peaks_in_the_drop_or_chorus() {
    for genre in Genre::ALL {
        let plan = song_plan(genre, TimeSignature::default());
        assert_eq!(plan.energy.len(), plan.total_bars as usize);
        assert!(plan.energy.iter().all(|e| (0.0..=1.0).contains(e)));
        let (peak_bar, _) = plan
            .energy
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let section = plan
            .sections
            .iter()
            .find(|s| (s.start_bar..s.start_bar + s.bars).contains(&(peak_bar as u32)))
            .unwrap();
        assert!(
            matches!(section.kind, SectionKind::Drop | SectionKind::Chorus),
            "{genre:?} peaks in {:?}",
            section.kind
        );
        assert!(plan.energy[0] < 0.5, "{genre:?} starts loud");
        assert!(plan.energy.last().unwrap() < &0.5, "{genre:?} ends loud");
    }
}

#[test]
fn jerk_plan_alternates_bass_and_cuts() {
    let plan = song_plan(Genre::Jerk, TimeSignature::default());
    let seconds = f64::from(plan.total_bars) * 4.0 * 60.0 / plan.bpm.0;
    assert!((75.0..=105.0).contains(&seconds), "jerk runs {seconds} s");
    let basses: Vec<_> = plan.sections.iter().filter_map(|s| s.bass).collect();
    assert!(basses.contains(&BassRhythm::Stabs) && basses.contains(&BassRhythm::Glide808));
    let moves: Vec<MoveKind> = plan
        .sections
        .iter()
        .flat_map(|s| s.moves.iter().map(|m| m.kind))
        .collect();
    for kind in [
        MoveKind::DrumCut,
        MoveKind::Pause,
        MoveKind::MelodyMute,
        MoveKind::Underwater,
        MoveKind::ClapSwitch,
    ] {
        assert!(moves.contains(&kind), "jerk plan has no {kind:?}");
    }
    let bridge = plan
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Break)
        .unwrap();
    assert!(!bridge.elements.contains(&Element::Drums));
    let outro = plan.sections.last().unwrap();
    assert!(!outro.elements.contains(&Element::Drums));
    let verse = &plan.sections[1];
    let cut = &verse.moves[0];
    assert_eq!(
        (cut.kind, cut.bar, cut.step, cut.steps),
        (MoveKind::DrumCut, 15, 8, 8)
    );
    assert_eq!(cut.start.0, u64::from(verse.start_bar + 15) * 384 + 8 * 24);
    assert_eq!(cut.length.0, 8 * 24);
    for section in &plan.sections {
        for m in &section.moves {
            assert!(
                u64::from(m.bar) * 16 + u64::from(m.step + m.steps) <= u64::from(section.bars) * 16
            );
        }
    }
}

#[test]
fn older_genres_have_no_moves_or_bass() {
    for genre in [Genre::Trap, Genre::House, Genre::Pop] {
        let plan = song_plan(genre, TimeSignature::default());
        assert!(
            plan.sections
                .iter()
                .all(|s| s.moves.is_empty() && s.bass.is_none())
        );
        let json = serde_json::to_value(&plan).unwrap();
        assert!(json["sections"][0].get("moves").is_none());
    }
}
