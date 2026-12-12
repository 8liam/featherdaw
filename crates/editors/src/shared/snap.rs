//! Zoom-aware line snapping and display grid.
//!
//! Editors snap `Snap::Beat` to the beat unit of the time signature, such as
//! an eighth note in 6/8, where core snaps it to a quarter note.

use studio_core::config::SNAP_MIDPOINT_DIVISOR;
use studio_core::time::{ticks_per_bar, ticks_per_signature_beat};
use studio_core::{Snap, SnapRound, Tick, TimeSignature};

use super::config::{MIN_BAR_LABEL_PX, MIN_GRID_PX};

/// How strongly a grid line at some tick is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineKind {
    /// First tick of a bar.
    Bar,
    /// First tick of a beat of the signature.
    Beat,
    /// Any other grid line.
    Step,
}

/// The kind of grid line at `tick`.
pub(crate) fn line_kind(tick: u64, signature: TimeSignature) -> LineKind {
    if tick.is_multiple_of(ticks_per_bar(signature).0) {
        LineKind::Bar
    } else if tick.is_multiple_of(ticks_per_signature_beat(signature).0) {
        LineKind::Beat
    } else {
        LineKind::Step
    }
}

/// Moves `tick` onto the grid. `Snap::Beat` follows the signature's beat unit.
pub(crate) fn snap_tick(
    tick: Tick,
    snap: Snap,
    signature: TimeSignature,
    round: SnapRound,
) -> Tick {
    if snap != Snap::Beat {
        return studio_core::time::snap_tick(tick, snap, signature, round);
    }
    let grid = ticks_per_signature_beat(signature).0.max(1);
    let offset = tick.0 % grid;
    let floor = Tick(tick.0 - offset);
    let up = match round {
        SnapRound::Floor => false,
        SnapRound::Nearest => offset >= grid.div_ceil(SNAP_MIDPOINT_DIVISOR),
        SnapRound::Ceil => offset > 0,
    };
    if up {
        floor.saturating_add(Tick(grid))
    } else {
        floor
    }
}

pub(super) fn line_snap(scale: f64, signature: TimeSignature) -> Snap {
    let bar = ticks_per_bar(signature).0;
    [
        Snap::QuarterStep,
        Snap::HalfStep,
        Snap::Step,
        Snap::Beat,
        Snap::Bar,
    ]
    .into_iter()
    .find(|snap| {
        let cell = cell_size(*snap, signature).0.max(1);
        bar.is_multiple_of(cell) && cell as f64 * scale >= MIN_GRID_PX
    })
    .unwrap_or(Snap::Bar)
}

pub(crate) fn cell_size(snap: Snap, signature: TimeSignature) -> Tick {
    snap_tick(Tick(1), snap, signature, SnapRound::Ceil)
}

pub(super) fn resolved(snap: Snap, scale: f64, signature: TimeSignature) -> Snap {
    if snap == Snap::Line {
        line_snap(scale, signature)
    } else {
        snap
    }
}

pub(crate) fn grid_spacing(scale: f64, signature: TimeSignature) -> u64 {
    let bar = ticks_per_bar(signature).0;
    let cell = cell_size(line_snap(scale, signature), signature).0;
    if cell < bar {
        return cell;
    }
    let grouping = (MIN_GRID_PX / (bar as f64 * scale)).ceil().max(1.0) as u64;
    bar.saturating_mul(grouping.next_power_of_two())
}

/// Bars between ruler numbers: the smallest power of two that keeps labels
/// `MIN_BAR_LABEL_PX` apart at `scale` pixels per tick.
pub(crate) fn bar_label_stride(scale: f64, signature: TimeSignature) -> u64 {
    let bar_px = ticks_per_bar(signature).0 as f64 * scale;
    if bar_px <= 0.0 {
        return 1;
    }
    let bars = (MIN_BAR_LABEL_PX / bar_px).ceil().max(1.0) as u64;
    bars.next_power_of_two()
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
    fn bar_labels_thin_out_when_zoomed_out() {
        let signature = TimeSignature::default();
        // 384 ticks a bar in 4/4.
        assert_eq!(bar_label_stride(0.9, signature), 1);
        assert_eq!(bar_label_stride(0.045, signature), 2);
        assert_eq!(bar_label_stride(0.02, signature), 4);
        assert_eq!(bar_label_stride(0.001, signature), 128);
        assert_eq!(bar_label_stride(0.0, signature), 1);
    }

    #[test]
    fn grid_preserves_bar_divisions_in_odd_meters() {
        let signature = TimeSignature {
            numerator: 7,
            denominator: 8,
        };
        assert_eq!(grid_spacing(0.2, signature), 48);
        assert_eq!(grid_spacing(0.1, signature), 336);
        assert_eq!(grid_spacing(0.025, signature), 672);
    }

    const THREE_FOUR: TimeSignature = TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    const SIX_EIGHT: TimeSignature = TimeSignature {
        numerator: 6,
        denominator: 8,
    };

    #[test]
    fn beat_cells_follow_the_beat_unit() {
        assert_eq!(cell_size(Snap::Beat, THREE_FOUR), Tick(96));
        assert_eq!(cell_size(Snap::Beat, SIX_EIGHT), Tick(48));
        assert_eq!(cell_size(Snap::Bar, THREE_FOUR), Tick(288));
        assert_eq!(cell_size(Snap::Bar, SIX_EIGHT), Tick(288));
        assert_eq!(cell_size(Snap::Step, SIX_EIGHT), Tick(24));
    }

    #[test]
    fn beat_snap_rounds_to_the_beat_unit() {
        let at = |tick, signature, round| snap_tick(Tick(tick), Snap::Beat, signature, round).0;
        assert_eq!(at(70, SIX_EIGHT, SnapRound::Nearest), 48);
        assert_eq!(at(72, SIX_EIGHT, SnapRound::Nearest), 96);
        assert_eq!(at(70, THREE_FOUR, SnapRound::Nearest), 96);
        assert_eq!(at(47, THREE_FOUR, SnapRound::Nearest), 0);
        assert_eq!(at(1, SIX_EIGHT, SnapRound::Ceil), 48);
        assert_eq!(at(95, SIX_EIGHT, SnapRound::Floor), 48);
        assert_eq!(
            snap_tick(Tick(300), Snap::Bar, THREE_FOUR, SnapRound::Floor),
            Tick(288)
        );
    }

    #[test]
    fn grid_lines_follow_the_signature() {
        assert_eq!(line_kind(48, SIX_EIGHT), LineKind::Beat);
        assert_eq!(line_kind(48, THREE_FOUR), LineKind::Step);
        assert_eq!(line_kind(96, THREE_FOUR), LineKind::Beat);
        assert_eq!(line_kind(288, THREE_FOUR), LineKind::Bar);
        assert_eq!(line_kind(288, SIX_EIGHT), LineKind::Bar);
        assert_eq!(line_kind(384, THREE_FOUR), LineKind::Beat);
        assert_eq!(line_kind(384, TimeSignature::default()), LineKind::Bar);
    }

    #[test]
    fn zoom_grid_follows_the_signature() {
        // A beat cell of 48 ticks is 9.6 px here, a 96-tick one 19.2 px, and
        // a step of 24 ticks too narrow at 4.8 px.
        let scale = 0.2;
        assert_eq!(line_snap(scale, SIX_EIGHT), Snap::Beat);
        assert_eq!(grid_spacing(scale, SIX_EIGHT), 48);
        assert_eq!(line_snap(scale, THREE_FOUR), Snap::Beat);
        assert_eq!(grid_spacing(scale, THREE_FOUR), 96);
        // Bars of 288 ticks group in powers of two once bars are too narrow.
        assert_eq!(grid_spacing(0.02, THREE_FOUR), 576);
        assert_eq!(grid_spacing(0.02, SIX_EIGHT), 576);
        assert_eq!(grid_spacing(0.02, TimeSignature::default()), 768);
    }
}
