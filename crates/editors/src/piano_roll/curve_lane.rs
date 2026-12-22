//! Per-note bend, pressure and slide curves in the event lane. Each curve
//! is drawn under its own note: a drag draws points on the snap grid and a
//! right-drag erases them.

use std::sync::Arc;

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size};
use studio_core::{
    CurvePoint, ExpressionKind, NOTE_CURVE_POINTS_MAX, Note, NoteCurves, Tick, curve_value,
};

use super::config::{CURVE_BASE_ALPHA, CURVE_BEND_SPANS, CURVE_LINE_WIDTH, CURVE_POINT_SIZE};

/// The semitones the lane's top and bottom stand for: the smallest of
/// `CURVE_BEND_SPANS` that no bend in `notes` reaches.
pub(crate) fn bend_span<'a>(notes: impl Iterator<Item = &'a Note>) -> f32 {
    let widest = notes
        .filter_map(|note| note.expr.curves.as_ref())
        .flat_map(|curves| &curves.bend)
        .fold(0.0_f32, |widest, point| widest.max(point.value.abs()));
    let [.., last] = CURVE_BEND_SPANS;
    CURVE_BEND_SPANS
        .into_iter()
        .find(|span| widest < *span)
        .unwrap_or(last)
}

/// A curve value as a lane height, 0 to 1.
pub(crate) fn height(kind: ExpressionKind, value: f32, span: f32) -> f32 {
    match kind {
        ExpressionKind::Bend => 0.5 + value / (2.0 * span),
        ExpressionKind::Pressure | ExpressionKind::Timbre => value,
    }
}

/// The curve value at a lane height.
pub(crate) fn value(kind: ExpressionKind, height: f32, span: f32) -> f32 {
    match kind {
        ExpressionKind::Bend => (height * 2.0 - 1.0) * span,
        ExpressionKind::Pressure | ExpressionKind::Timbre => height,
    }
}

fn points(note: &Note, kind: ExpressionKind) -> &[CurvePoint] {
    note.expr
        .curves
        .as_ref()
        .map_or(&[], |curves| curves.points(kind))
}

/// The value `note` has `at` ticks after its start.
pub(crate) fn value_at(note: &Note, kind: ExpressionKind, at: Tick) -> f32 {
    curve_value(points(note, kind), at.0 as f64).unwrap_or(kind.neutral())
}

fn change(note: &mut Note, kind: ExpressionKind, change: impl FnOnce(&mut Vec<CurvePoint>)) {
    let mut curves = note
        .expr
        .curves
        .take()
        .map_or_else(NoteCurves::default, Arc::unwrap_or_clone);
    change(curves.points_mut(kind));
    note.expr.curves = curves.shared();
}

/// Puts a point at song or pattern tick `at`, held inside the note, in
/// place of one already there. A full curve keeps its points.
pub(crate) fn draw(note: &mut Note, kind: ExpressionKind, at: Tick, value: f32) {
    let at = at.saturating_sub(note.start).min(note.length);
    change(note, kind, |points| {
        let index = points.partition_point(|point| point.at < at);
        let new = CurvePoint { at, value };
        let full = points.len() >= NOTE_CURVE_POINTS_MAX;
        match points.get_mut(index) {
            Some(point) if point.at == at => *point = new,
            _ if full => {}
            _ => points.insert(index, new),
        }
    });
}

/// Removes the points between song or pattern ticks `from` and `to`.
pub(crate) fn erase(note: &mut Note, kind: ExpressionKind, from: Tick, to: Tick) {
    let start = note.start;
    change(note, kind, |points| {
        points.retain(|point| !(from..=to).contains(&start.saturating_add(point.at)));
    });
}

/// The note whose curve passes closest to lane height `at_height` at `at`,
/// among the notes sounding there.
pub(crate) fn pick<'a>(
    notes: impl Iterator<Item = &'a Note>,
    kind: ExpressionKind,
    at: Tick,
    at_height: f32,
    span: f32,
) -> Option<&'a Note> {
    let distance = |note: &Note| {
        let value = value_at(note, kind, at.saturating_sub(note.start));
        (height(kind, value, span) - at_height).abs()
    };
    notes
        .filter(|note| note.start <= at && at < note.start.saturating_add(note.length))
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// Paints `note`'s curve over its length. A note without one gets a faint
/// line at the neutral value.
pub(crate) fn paint(
    note: &Note,
    kind: ExpressionKind,
    span: f32,
    lane: Bounds<Pixels>,
    x: impl Fn(Tick) -> f32,
    color: Hsla,
    window: &mut Window,
) {
    let place = |at: Tick, value: f32| -> Point<Pixels> {
        let share = height(kind, value, span).clamp(0.0, 1.0);
        point(
            lane.left() + px(x(note.start.saturating_add(at))),
            lane.bottom() - lane.size.height * share,
        )
    };
    let points = points(note, kind);
    let inside = points.iter().filter(|point| point.at <= note.length);
    let mut line = PathBuilder::stroke(px(CURVE_LINE_WIDTH));
    line.move_to(place(Tick::ZERO, value_at(note, kind, Tick::ZERO)));
    for at in inside.clone() {
        line.line_to(place(at.at, at.value));
    }
    line.line_to(place(note.length, value_at(note, kind, note.length)));
    let ink = if points.is_empty() {
        color.opacity(CURVE_BASE_ALPHA)
    } else {
        color
    };
    if let Ok(path) = line.build() {
        window.paint_path(path, ink);
    }
    let side = px(CURVE_POINT_SIZE);
    for at in inside {
        let center = place(at.at, at.value);
        let corner = point(center.x - side / 2.0, center.y - side / 2.0);
        window.paint_quad(fill(Bounds::new(corner, size(side, side)), color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteExpression, NoteId};

    const BEND: ExpressionKind = ExpressionKind::Bend;

    fn note(start: u64) -> Note {
        Note {
            id: NoteId(1),
            start: Tick(start),
            length: Tick(96),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        }
    }

    #[test]
    fn drawing_adds_moves_and_keeps_points_inside_the_note() {
        let mut note = note(48);
        draw(&mut note, BEND, Tick(72), 2.0);
        draw(&mut note, BEND, Tick(0), 1.0);
        draw(&mut note, BEND, Tick(72), 3.0);
        draw(&mut note, BEND, Tick(900), 4.0);
        let drawn: Vec<_> = points(&note, BEND)
            .iter()
            .map(|point| (point.at.0, point.value))
            .collect();
        assert_eq!(drawn, [(0, 1.0), (24, 3.0), (96, 4.0)]);
    }

    #[test]
    fn erasing_the_last_point_removes_the_curves() {
        let mut note = note(48);
        draw(&mut note, BEND, Tick(72), 2.0);
        erase(&mut note, BEND, Tick(0), Tick(71));
        assert!(note.expr.curves.is_some());
        erase(&mut note, BEND, Tick(72), Tick(72));
        assert_eq!(note.expr.curves, None);
    }

    #[test]
    fn the_bend_span_grows_with_the_widest_bend() {
        let mut wide = note(0);
        assert_eq!(bend_span([&wide].into_iter()), 12.0);
        draw(&mut wide, BEND, Tick(0), -12.0);
        assert_eq!(bend_span([&wide].into_iter()), 48.0);
        draw(&mut wide, BEND, Tick(0), 96.0);
        assert_eq!(bend_span([&wide].into_iter()), 96.0);
    }

    #[test]
    fn heights_and_values_match() {
        for kind in ExpressionKind::ALL {
            let back = value(kind, height(kind, 0.25, 12.0), 12.0);
            assert!((back - 0.25).abs() < 1e-5, "{kind:?}: {back}");
        }
        assert_eq!(height(BEND, 0.0, 12.0), 0.5);
    }

    #[test]
    fn the_nearest_curve_of_a_chord_is_picked() {
        let (mut low, mut high) = (note(0), note(0));
        high.id = NoteId(2);
        draw(&mut low, BEND, Tick(0), -6.0);
        draw(&mut high, BEND, Tick(0), 6.0);
        let at = |tick, height| {
            pick([&low, &high].into_iter(), BEND, Tick(tick), height, 12.0).map(|note| note.id)
        };
        assert_eq!(at(10, 0.9), Some(NoteId(2)));
        assert_eq!(at(10, 0.1), Some(NoteId(1)));
        assert_eq!(at(96, 0.1), None);
    }
}
