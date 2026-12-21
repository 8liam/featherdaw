//! Picking ink that can be read on a color the theme does not control.

use gpui::{Hsla, Rgba};

use super::config::{
    CONTRAST_FLARE, GRAPHIC_CONTRAST, LIGHTNESS_STEP, LIGHTNESS_STEPS, LUMINANCE_WEIGHTS,
    SRGB_GAMMA, SRGB_LINEAR_MAX, SRGB_LINEAR_SLOPE, SRGB_OFFSET,
};
use super::types::ThemeColors;

/// WCAG relative luminance of an opaque color.
fn luminance(color: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = color.into();
    [r, g, b]
        .into_iter()
        .zip(LUMINANCE_WEIGHTS)
        .map(|(channel, weight)| {
            let linear = if channel <= SRGB_LINEAR_MAX {
                channel / SRGB_LINEAR_SLOPE
            } else {
                ((channel + SRGB_OFFSET) / (1.0 + SRGB_OFFSET)).powf(SRGB_GAMMA)
            };
            linear * weight
        })
        .sum()
}

/// WCAG contrast ratio of two opaque colors, from 1 to 21.
pub(super) fn contrast(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + CONTRAST_FLARE) / (a.min(b) + CONTRAST_FLARE)
}

impl ThemeColors {
    /// The ink, `clip_ink` or its inverse, that reads best on the opaque
    /// color `face`. For text and notes over project colors, which are user
    /// data and may be of any lightness.
    pub fn ink_on(&self, face: Hsla) -> Hsla {
        if contrast(self.clip_ink, face) >= contrast(self.clip_ink_inverse, face) {
            self.clip_ink
        } else {
            self.clip_ink_inverse
        }
    }

    /// `ink`, darkened on a light `face` or lightened on a dark one until
    /// lines in it read at the WCAG graphic contrast. Unchanged when it
    /// already does.
    pub fn legible_on(&self, ink: Hsla, face: Hsla) -> Hsla {
        let toward = if luminance(face) > luminance(ink) {
            -LIGHTNESS_STEP
        } else {
            LIGHTNESS_STEP
        };
        let mut color = ink;
        for _ in 0..LIGHTNESS_STEPS {
            if contrast(color, face) >= GRAPHIC_CONTRAST {
                break;
            }
            color.l = (color.l + toward).clamp(0.0, 1.0);
        }
        color
    }

    /// These colors with the accent and playhead legible on the background,
    /// for curves, samples and steps drawn there.
    pub fn for_pictures(self) -> Self {
        Self {
            accent: self.legible_on(self.accent, self.background),
            playhead: self.legible_on(self.playhead, self.background),
            ..self
        }
    }
}
