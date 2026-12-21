//! Bars of the timeline: the song signature from tick 0, changed by time
//! signature markers (FL's time signature markers). The playlist grid, bar
//! numbers and snap follow it; the piano roll keeps the song signature.

use studio_core::time::ticks_per_bar;
use studio_core::{Snap, SnapRound, Tick, TimeMarker, TimeSignature};

use super::snap::snap_tick;

/// One stretch of one time signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MeterSegment {
    /// First tick.
    pub(crate) start: Tick,
    pub(crate) signature: TimeSignature,
    /// Bars before it, counting a bar cut short by it as a whole one.
    pub(crate) first_bar: u64,
}

/// Every signature change of the timeline, sorted by start; the first
/// starts at tick 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Meter {
    segments: Vec<MeterSegment>,
}

impl Default for Meter {
    fn default() -> Self {
        Self::constant(TimeSignature::default())
    }
}

impl Meter {
    /// One signature for the whole timeline.
    pub(crate) fn constant(signature: TimeSignature) -> Self {
        Self {
            segments: vec![MeterSegment {
                start: Tick::ZERO,
                signature,
                first_bar: 0,
            }],
        }
    }

    /// `signature` from tick 0, then each valid marker signature from its
    /// marker on. `markers` are sorted by position.
    pub(crate) fn new(signature: TimeSignature, markers: &[TimeMarker]) -> Self {
        let mut meter = Self::constant(signature);
        let changes = markers.iter().filter_map(|marker| {
            let signature = marker.signature.filter(|s| s.is_valid())?;
            Some((marker.at, signature))
        });
        for (at, signature) in changes {
            let Some(last) = meter.segments.last_mut() else {
                continue;
            };
            if at <= last.start {
                last.signature = signature;
                continue;
            }
            let bar = ticks_per_bar(last.signature).0.max(1);
            let first_bar = last.first_bar + (at.0 - last.start.0).div_ceil(bar);
            meter.segments.push(MeterSegment {
                start: at,
                signature,
                first_bar,
            });
        }
        meter
    }

    pub(crate) fn segments(&self) -> &[MeterSegment] {
        &self.segments
    }

    /// Moves `tick` onto the grid of its segment, counted from the segment
    /// start, never past the next segment's start.
    pub(crate) fn snap(&self, tick: Tick, snap: Snap, round: SnapRound) -> Tick {
        let index = self
            .segments
            .partition_point(|segment| segment.start <= tick)
            .saturating_sub(1);
        let Some(segment) = self.segments.get(index) else {
            return tick;
        };
        let local = snap_tick(
            Tick(tick.0.saturating_sub(segment.start.0)),
            snap,
            segment.signature,
            round,
        );
        let snapped = segment.start.saturating_add(local);
        self.segments
            .get(index + 1)
            .map_or(snapped, |next| snapped.min(next.start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{MarkerAction, MarkerId};

    const THREE_FOUR: TimeSignature = TimeSignature {
        numerator: 3,
        denominator: 4,
    };

    fn marker(at: u64, signature: Option<TimeSignature>) -> TimeMarker {
        TimeMarker {
            id: MarkerId(at),
            at: Tick(at),
            name: String::new(),
            action: MarkerAction::None,
            signature,
        }
    }

    #[test]
    fn markers_start_new_bars_and_count_a_cut_bar_whole() {
        // Two bars of 4/4, then 3/4 from half way through bar three.
        let meter = Meter::new(
            TimeSignature::default(),
            &[
                marker(96, None),
                marker(960, Some(THREE_FOUR)),
                marker(1248, Some(TimeSignature::default())),
            ],
        );
        let starts: Vec<_> = meter
            .segments()
            .iter()
            .map(|s| (s.start.0, s.first_bar))
            .collect();
        assert_eq!(starts, vec![(0, 0), (960, 3), (1248, 4)]);
        let at_zero = Meter::new(TimeSignature::default(), &[marker(0, Some(THREE_FOUR))]);
        assert_eq!(at_zero, Meter::constant(THREE_FOUR));
    }

    #[test]
    fn snap_counts_from_the_segment_start_and_stops_at_the_next() {
        let meter = Meter::new(
            TimeSignature::default(),
            &[marker(960, Some(THREE_FOUR)), marker(1100, None)],
        );
        // Bars of 288 ticks from tick 960.
        assert_eq!(
            meter.snap(Tick(1300), Snap::Bar, SnapRound::Floor),
            Tick(1248)
        );
        assert_eq!(
            meter.snap(Tick(900), Snap::Bar, SnapRound::Nearest),
            Tick(768)
        );
        assert_eq!(meter.snap(Tick(950), Snap::Bar, SnapRound::Ceil), Tick(960));
        assert_eq!(
            meter.snap(Tick(100), Snap::Bar, SnapRound::Nearest),
            Tick(0)
        );
        assert_eq!(
            meter.snap(Tick(1000), Snap::Beat, SnapRound::Ceil),
            Tick(1056)
        );
    }
}
