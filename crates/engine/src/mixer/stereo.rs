//! Per-track stereo tools: swap, separation and phase invert.

use studio_core::RenderStereo;

/// Side gain at the neutral separation; separation adds to it.
const UNITY_SIDE: f32 = 1.0;
/// Mid and side are the half sum and half difference of the two sides.
const HALF: f32 = 0.5;

/// Applies `stereo` to one interleaved stereo frame, in FL's order: swap,
/// then separation, then polarity.
pub(crate) fn apply(frame: &mut [f32; 2], stereo: RenderStereo) {
    if stereo.swap {
        frame.swap(0, 1);
    }
    if stereo.separation != studio_core::DEFAULT_STEREO_SEPARATION {
        let mid = (frame[0] + frame[1]) * HALF;
        let side = (frame[0] - frame[1]) * HALF * (UNITY_SIDE + stereo.separation);
        frame[0] = mid + side;
        frame[1] = mid - side;
    }
    if stereo.phase_inverted {
        frame[0] = -frame[0];
        frame[1] = -frame[1];
    }
}

/// Whether `stereo` changes nothing, so the per-frame work can be skipped.
pub(crate) fn is_neutral(stereo: RenderStereo) -> bool {
    stereo == RenderStereo::NEUTRAL
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{STEREO_SEPARATION_MAX, STEREO_SEPARATION_MIN};

    fn run(stereo: RenderStereo) -> [f32; 2] {
        let mut frame = [0.75, 0.25];
        apply(&mut frame, stereo);
        frame
    }

    #[test]
    fn neutral_leaves_the_frame_alone() {
        assert!(is_neutral(RenderStereo::NEUTRAL));
        assert_eq!(run(RenderStereo::NEUTRAL), [0.75, 0.25]);
    }

    #[test]
    fn swap_and_phase_trade_and_flip_the_sides() {
        let swapped = RenderStereo {
            swap: true,
            ..RenderStereo::NEUTRAL
        };
        assert_eq!(run(swapped), [0.25, 0.75]);
        let inverted = RenderStereo {
            phase_inverted: true,
            ..RenderStereo::NEUTRAL
        };
        assert_eq!(run(inverted), [-0.75, -0.25]);
    }

    #[test]
    fn separation_narrows_to_mono_and_widens_the_side() {
        let mono = RenderStereo {
            separation: STEREO_SEPARATION_MIN,
            ..RenderStereo::NEUTRAL
        };
        assert_eq!(run(mono), [0.5, 0.5]);
        let wide = RenderStereo {
            separation: STEREO_SEPARATION_MAX,
            ..RenderStereo::NEUTRAL
        };
        assert_eq!(run(wide), [1.0, 0.0]);
    }
}
