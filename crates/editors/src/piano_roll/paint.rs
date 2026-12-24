//! Piano roll note faces and their slide and portamento marks.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, fill, point, px, size};
use studio_core::{Glide, Note};
use studio_ui::ThemeColors;

use super::config::{
    COLOR_GROUP_HUE_STEP, GLIDE_MARK_MIN_WIDTH, NOTE_CORNER, PORTA_FLAG_WIDTH, SLIDE_MARK_SHARE,
};

const MIN_NOTE_LIGHT: f32 = 0.42;

/// `base` (the group 0 face) turned to the note's color group, before
/// velocity shading.
pub(crate) fn group_color(note: &Note, base: Hsla) -> Hsla {
    let turn = f32::from(note.expr.color.0) * COLOR_GROUP_HUE_STEP;
    Hsla {
        h: (base.h + turn).fract(),
        ..base
    }
}

pub(crate) fn note_color(note: &Note, selected: bool, colors: ThemeColors) -> Hsla {
    if selected {
        colors.note_selected
    } else if note.muted {
        colors.muted
    } else {
        let base = group_color(note, colors.note);
        Hsla {
            l: base.l * (MIN_NOTE_LIGHT + (1.0 - MIN_NOTE_LIGHT) * note.velocity.clamp(0.0, 1.0)),
            ..base
        }
    }
}

/// Draws FL's glide marks: a triangle pointing right over a slide note and a
/// flag at the start of a portamento note.
pub(crate) fn glide_mark(note: &Note, bounds: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    if bounds.size.width < px(GLIDE_MARK_MIN_WIDTH) {
        return;
    }
    match note.expr.glide {
        Glide::Off => {}
        Glide::Slide => {
            let height = bounds.size.height * SLIDE_MARK_SHARE;
            let top = bounds.top() + (bounds.size.height - height) / 2.0;
            let left = bounds.left() + px(1.0);
            let width = height.min(bounds.size.width - px(2.0));
            let mut path = PathBuilder::fill();
            path.move_to(point(left, top));
            path.line_to(point(left + width, top + height / 2.0));
            path.line_to(point(left, top + height));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, ink);
            }
        }
        Glide::Portamento => {
            let flag = Bounds::new(
                bounds.origin,
                size(px(PORTA_FLAG_WIDTH), bounds.size.height / 2.0),
            );
            window.paint_quad(fill(flag, ink));
        }
    }
}

/// Leave a seam between adjacent notes without changing their hit boxes.
pub(crate) fn note_face(mut bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    if bounds.size.width > px(0.0) && bounds.size.height > px(0.0) {
        bounds.size.width = (bounds.size.width - px(1.0)).max(px(1.0));
        // A larger radius than half a side would draw outside a short note.
        let corner = px(NOTE_CORNER)
            .min(bounds.size.width / 2.0)
            .min(bounds.size.height / 2.0);
        window.paint_quad(fill(bounds, color).corner_radii(corner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteColor, NoteExpression, NoteId, Tick};

    #[test]
    fn color_groups_turn_the_hue() {
        let base = gpui::hsla(0.3, 0.5, 0.5, 1.0);
        let mut note = Note {
            id: NoteId(1),
            start: Tick(0),
            length: Tick(24),
            key: 60,
            velocity: 1.0,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        };
        let first = group_color(&note, base);
        note.expr.color = NoteColor::new(8);
        let opposite = group_color(&note, base);
        assert_eq!(first.l, opposite.l);
        assert!((first.h - opposite.h).abs() > 0.4);
    }
}
