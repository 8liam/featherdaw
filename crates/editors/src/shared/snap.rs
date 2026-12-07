//! Zoom-aware line snapping and display grid.

use studio_core::time::{snap_tick, ticks_per_bar, ticks_per_beat, ticks_per_step};
use studio_core::{Snap, SnapRound, Tick, TimeSignature};

use super::config::MIN_GRID_PX;

pub(super) fn line_snap(scale: f64, signature: TimeSignature) -> Snap {
    [
        Snap::QuarterStep,
        Snap::HalfStep,
        Snap::Step,
        Snap::Beat,
        Snap::Bar,
    ]
    .into_iter()
    .find(|snap| cell_size(*snap, signature).0 as f64 * scale >= MIN_GRID_PX)
    .unwrap_or(Snap::Bar)
}

pub(super) fn cell_size(snap: Snap, signature: TimeSignature) -> Tick {
    snap_tick(Tick(1), snap, signature, SnapRound::Ceil)
}

pub(super) fn resolved(snap: Snap, scale: f64, signature: TimeSignature) -> Snap {
    if snap == Snap::Line {
        line_snap(scale, signature)
    } else {
        snap
    }
}

pub(super) fn grid_spacing(scale: f64, signature: TimeSignature) -> u64 {
    let bar = ticks_per_bar(signature).0;
    let beat = ticks_per_beat().0;
    let step = ticks_per_step().0;
    let fits = |size: u64| size as f64 * scale >= MIN_GRID_PX;
    if bar.is_multiple_of(step) && fits(step) {
        return step;
    }
    if bar.is_multiple_of(beat) && fits(beat) {
        return beat;
    }
    let grouping = (MIN_GRID_PX / (bar as f64 * scale)).ceil().max(1.0) as u64;
    bar.saturating_mul(grouping.next_power_of_two())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_snap_follows_zoom() {
        let signature = TimeSignature::default();
        assert_eq!(line_snap(2.0, signature), Snap::QuarterStep);
        assert_eq!(line_snap(0.6, signature), Snap::Step);
        assert_eq!(line_snap(0.2, signature), Snap::Beat);
        assert_eq!(line_snap(0.025, signature), Snap::Bar);
        assert_eq!(resolved(Snap::None, 0.025, signature), Snap::None);
        assert_eq!(resolved(Snap::HalfStep, 0.025, signature), Snap::HalfStep);
    }

    #[test]
    fn grid_preserves_bar_divisions_in_odd_meters() {
        let signature = TimeSignature {
            numerator: 7,
            denominator: 8,
        };
        assert_eq!(grid_spacing(0.2, signature), 336);
        assert_eq!(grid_spacing(0.025, signature), 672);
    }
}
