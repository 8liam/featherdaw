//! Phase warps: ways to read a cycle other than straight through. The jump
//! hard sync makes and the corners sync and mirror make are band-limited
//! with the shared polyBLEP and polyBLAMP residuals, scaled to the size the
//! frame gives them.

use std::f64::consts::TAU;

use super::config::*;
use crate::builtin::instrument::{Fast, Maths, blamp, blep};

/// Longest phase the slopes at a sync restart are measured over, so few
/// harmonics still read as straight.
const MAX_SLOPE_SPAN: f64 = 0.05;
/// Phase the slope at a mirror's turn is measured over.
const MIRROR_SLOPE_SPAN: f64 = 1.0 / FRAME_SIZE as f64;

/// One oscillator's warp for one control period.
#[derive(Clone, Copy, Default)]
pub(super) enum Warp {
    #[default]
    Off,
    /// Pushes the phase by a sine of this depth, in cycles.
    Bend(f64),
    /// Reads the cycle `ratio` times over, restarting with the note.
    Sync { ratio: f64, jump: f64, corner: f64 },
    /// Fades to the cycle read forwards then backwards.
    Mirror { amount: f64, corner: f64 },
    /// Moves the phase by the other oscillator, this many cycles.
    Fm(f64),
}

/// How much faster than the note a warp reads the cycle at its fastest, in
/// cycles per sample, so the caller can pick a copy without aliases.
/// `other_step` is the modulating oscillator's own step.
pub(super) fn fastest_step(mode: usize, amount: f64, step: f64, other_step: f64) -> f64 {
    if amount <= 0.0 {
        return step;
    }
    match mode {
        WARP_BEND_UP | WARP_BEND_DOWN => step * (1.0 + amount * MAX_BEND),
        WARP_SYNC => step * sync_ratio(amount, step),
        WARP_MIRROR => step * 2.0,
        WARP_FM => step + TAU * fm_depth(amount, step, other_step) * other_step,
        _ => step,
    }
}

/// The sync ratio at `amount`, held where even the slave's fundamental
/// stays below `MAX_SYNC_STEP`.
fn sync_ratio(amount: f64, step: f64) -> f64 {
    (1.0 + amount * (MAX_SYNC_RATIO - 1.0)).min((MAX_SYNC_STEP / step).max(1.0))
}

/// The FM depth at `amount`, held where the sidebands of the fundamental
/// stay below Nyquist: by Carson's rule they reach `TAU * depth + 1`
/// modulator steps from it.
fn fm_depth(amount: f64, step: f64, other_step: f64) -> f64 {
    let room = (MAX_HARMONIC_STEP - step - other_step) / (TAU * other_step);
    (amount * MAX_FM_DEPTH).min(room.max(0.0))
}

impl Warp {
    /// The warp `mode` at `amount` (0 to 1) of the cycle `read` returns, for
    /// oscillators moving `step` and `other_step` per sample.
    pub(super) fn new(
        mode: usize,
        amount: f64,
        step: f64,
        other_step: f64,
        read: impl Fn(f64) -> f64,
    ) -> Self {
        if amount <= 0.0 {
            return Self::Off;
        }
        match mode {
            WARP_BEND_UP => Self::Bend(amount * MAX_BEND / TAU),
            WARP_BEND_DOWN => Self::Bend(-amount * MAX_BEND / TAU),
            WARP_SYNC => {
                let ratio = sync_ratio(amount, step);
                let end = ratio.fract();
                // Slopes over the sample either side of the restart.
                let span = (ratio * step).min(MAX_SLOPE_SPAN);
                let before = (read(end) - read((end - span).rem_euclid(1.0))) / span;
                let after = (read(span) - read(0.0)) / span;
                Self::Sync {
                    ratio,
                    jump: read(0.0) - read(end),
                    corner: ratio * (after - before),
                }
            }
            // The read turns back at its start and middle, both the
            // cycle's phase 0: the slope there flips sign.
            WARP_MIRROR => {
                let span = MIRROR_SLOPE_SPAN;
                Self::Mirror {
                    amount,
                    corner: 4.0 * (read(span) - read(0.0)) / span,
                }
            }
            WARP_FM => Self::Fm(fm_depth(amount, step, other_step)),
            _ => Self::Off,
        }
    }

    /// The warped cycle at `phase` (0 to 1), moving `step` per sample.
    /// `other` is the modulating oscillator's sample.
    #[inline]
    pub(super) fn sample(
        self,
        phase: f64,
        step: f64,
        other: f64,
        read: impl Fn(f64) -> f64,
    ) -> f64 {
        match self {
            Self::Off => read(phase),
            Self::Bend(depth) => read(phase + depth * Fast::sine(phase)),
            Self::Sync {
                ratio,
                jump,
                corner,
            } => {
                read((phase * ratio).fract())
                    + 0.5 * (jump * blep(phase, step) + corner * blamp(phase, step))
            }
            Self::Mirror { amount, corner } => {
                let straight = read(phase);
                let folded = read(1.0 - (2.0 * phase - 1.0).abs())
                    + 0.5 * corner * (blamp(phase, step) - blamp((phase + 0.5).fract(), step));
                straight + amount * (folded - straight)
            }
            Self::Fm(depth) => {
                let moved = phase + depth * other;
                read(moved - moved.floor())
            }
        }
    }
}
