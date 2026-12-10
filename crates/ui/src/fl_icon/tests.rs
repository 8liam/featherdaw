use std::collections::HashSet;

use gpui::{Bounds, point, px, size};

use super::config::GRID;
use super::paint::paths;
use super::types::{FlIcon, GridPoint, Shape};

const SIZES: [f32; 4] = [12.0, 14.0, 16.0, 18.0];

fn points(shape: &Shape) -> Vec<GridPoint> {
    match *shape {
        Shape::Line(points) | Shape::Polygon(points, _) | Shape::Dashed(points) => points.to_vec(),
        Shape::Rect(min, max, _) => vec![min, max],
        Shape::Circle([x, y], r, _) | Shape::Arc([x, y], r, _, _) => {
            vec![[x - r, y - r], [x + r, y + r]]
        }
    }
}

#[test]
fn all_lists_every_glyph_once() {
    let unique: HashSet<_> = FlIcon::ALL.iter().collect();
    assert_eq!(unique.len(), FlIcon::ALL.len());
}

#[test]
fn every_glyph_stays_on_the_grid() {
    for icon in FlIcon::ALL {
        assert!(!icon.shapes().is_empty(), "{icon:?} has no shapes");
        for shape in icon.shapes() {
            for [x, y] in points(shape) {
                assert!(
                    (0.0..=GRID).contains(&x) && (0.0..=GRID).contains(&y),
                    "{icon:?} leaves the grid at {x},{y}"
                );
            }
        }
    }
}

#[test]
fn every_glyph_builds_at_toolbar_sizes() {
    for icon in FlIcon::ALL {
        for side in SIZES {
            let bounds = Bounds::new(point(px(3.0), px(5.0)), size(px(side), px(side)));
            let built = paths(icon, bounds);
            assert_eq!(built.len(), icon.shapes().len());
            assert!(
                built.iter().all(Option::is_some),
                "{icon:?} failed to build at {side}px"
            );
        }
    }
}
