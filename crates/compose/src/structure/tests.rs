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
