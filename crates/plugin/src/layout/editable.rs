//! Edits to a breakpoint curve from clicks on its picture.

use super::config::PICK_RADIUS;

/// What a click on an editable curve does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveClick {
    /// Moves the point under the click there, or adds a point.
    Place,
    /// Removes the point under the click, keeping at least two.
    Remove,
}

/// `points` (rising `x`, all 0 to 1) after a click at `at`. A moved point
/// stays between its neighbours, and the first and last points keep their
/// `x`, so the curve always spans the same cycle.
pub fn edit_points(points: &[[f32; 2]], at: [f32; 2], click: CurveClick) -> Vec<[f32; 2]> {
    let at = at.map(|value| {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        }
    });
    let mut points = points.to_vec();
    let picked = points
        .iter()
        .enumerate()
        .map(|(index, [x, y])| (index, (x - at[0]).hypot(y - at[1])))
        .filter(|(_, distance)| *distance <= PICK_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index);
    match (click, picked) {
        (CurveClick::Remove, Some(index)) if points.len() > 2 => {
            points.remove(index);
        }
        (CurveClick::Remove, _) => {}
        (CurveClick::Place, Some(index)) => {
            let last = points.len() - 1;
            let x = if index == 0 || index == last {
                points[index][0]
            } else {
                at[0].clamp(points[index - 1][0], points[index + 1][0])
            };
            points[index] = [x, at[1]];
        }
        (CurveClick::Place, None) => {
            let index = points.partition_point(|[x, _]| *x <= at[0]);
            points.insert(index, at);
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];

    #[test]
    fn a_click_away_from_points_adds_one_in_order() {
        let points = edit_points(&LINE, [0.5, 0.2], CurveClick::Place);
        assert_eq!(points, vec![[0.0, 0.0], [0.5, 0.2], [1.0, 1.0]]);
    }

    #[test]
    fn a_click_on_a_point_moves_it_and_ends_keep_their_x() {
        let points = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
        let moved = edit_points(&points, [0.52, 0.53], CurveClick::Place);
        assert_eq!(moved[1], [0.52, 0.53]);
        let end = edit_points(&points, [0.99, 0.98], CurveClick::Place);
        assert_eq!(end[2], [1.0, 0.98]);
    }

    #[test]
    fn remove_keeps_two_points() {
        let points = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
        let fewer = edit_points(&points, [0.5, 0.5], CurveClick::Remove);
        assert_eq!(fewer, LINE.to_vec());
        assert_eq!(
            edit_points(&fewer, [0.0, 0.0], CurveClick::Remove),
            LINE.to_vec()
        );
    }

    #[test]
    fn bad_clicks_are_clamped() {
        let points = edit_points(&LINE, [f32::NAN, 2.0], CurveClick::Place);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
}
