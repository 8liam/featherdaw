use super::*;
use crate::genre::Genre;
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
