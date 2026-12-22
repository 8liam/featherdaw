//! Picking ink that can be read on a color the theme does not control.

use gpui::{Hsla, Rgba};

use super::config::{
    CONTRAST_FLARE, GRAPHIC_CONTRAST, LIGHTNESS_STEP, LIGHTNESS_STEPS, LUMINANCE_WEIGHTS,
    SRGB_GAMMA, SRGB_LINEAR_MAX, SRGB_LINEAR_SLOPE, SRGB_OFFSET,
};
use super::types::{AccentColors, ThemeColors};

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

/// `ink`, darkened on a light `face` or lightened on a dark one until
/// lines in it read at the WCAG graphic contrast. Unchanged when it
/// already does.
pub(super) fn legible_on(ink: Hsla, face: Hsla) -> Hsla {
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

    /// These colors with `accent` in place of the theme's own, on surfaces
    /// of its hue. Text, meters and warnings stay the theme's.
    pub fn with_accent(self, accent: AccentColors) -> Self {
        let tinted = |surface: Hsla| Hsla {
            h: accent.tint.h,
            s: accent.tint.s,
            ..surface
        };
        let panel = tinted(self.panel);
        Self {
            background: tinted(self.background),
            panel,
            panel_header: tinted(self.panel_header),
            title_bar: tinted(self.title_bar),
            border: tinted(self.border),
            hover: tinted(self.hover),
            selected: tinted(self.selected),
            step_off: tinted(self.step_off),
            grid_bar: tinted(self.grid_bar),
            grid_beat: tinted(self.grid_beat),
            grid_step: tinted(self.grid_step),
            accent: accent.accent,
            accent_hover: accent.hover,
            accent_active: accent.active,
            accent_ink: accent.ink,
            tool_active_glyph: accent.accent,
            fader_cap_selected: accent.accent,
            playhead: accent.accent,
            focus: legible_on(accent.accent, panel),
            ..self
        }
    }

    /// These colors with the accent and playhead legible on the background,
    /// for curves, samples and steps drawn there.
    pub fn for_pictures(self) -> Self {
        Self {
            accent: legible_on(self.accent, self.background),
            playhead: legible_on(self.playhead, self.background),
            ..self
        }
    }
}
