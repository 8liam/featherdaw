//! Key strip painting.

use gpui::{Bounds, Pixels, Window, fill, point, px, size};

use super::config::*;
use super::types::{KeyStrip, is_black_key};
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    strip: &KeyStrip,
    colors: ThemeColors,
    window: &mut Window,
) {
    let keys = strip.low..=strip.high;
    let whites = keys
        .clone()
        .filter(|key| !is_black_key(*key))
        .count()
        .max(1);
    let left = bounds.origin.x + px(INSET);
    let top = bounds.origin.y + px(INSET);
    let width = bounds.size.width - px(INSET * 2.0);
    let height = bounds.size.height - px(INSET * 2.0);
    let white = width / whites as f32;
    let black = white * BLACK_WIDTH;
    let in_zone = |key: u8| {
        strip
            .zones
            .iter()
            .any(|[low, high]| (*low.min(high)..=*high.max(low)).contains(&key))
    };
    // Left edge of each key: white keys tile, black keys straddle a seam.
    let mut edges = Vec::new();
    let mut seam = 0usize;
    for key in keys.clone() {
        if is_black_key(key) {
            edges.push((key, left + white * seam as f32 - black / 2.0, true));
        } else {
            edges.push((key, left + white * seam as f32, false));
            seam += 1;
        }
    }
    for &(key, x, _) in edges.iter().filter(|(_, _, black)| !black) {
        let bounds = Bounds::new(point(x, top), size(white - px(KEY_GAP), height));
        window.paint_quad(fill(bounds, colors.white_key));
        if in_zone(key) {
            window.paint_quad(fill(bounds, colors.accent.opacity(ZONE_ALPHA)));
        }
    }
    let black_height = height * BLACK_HEIGHT;
    for &(key, x, _) in edges.iter().filter(|(_, _, black)| *black) {
        let bounds = Bounds::new(point(x, top), size(black, black_height));
        window.paint_quad(fill(bounds, colors.black_key));
        if in_zone(key) {
            window.paint_quad(fill(bounds, colors.accent.opacity(ZONE_ALPHA)));
        }
    }
    for &(_, x, is_black) in edges.iter().filter(|(key, _, _)| strip.marks.contains(key)) {
        let (key_width, key_bottom) = if is_black {
            (black, top + black_height)
        } else {
            (white - px(KEY_GAP), top + height)
        };
        let mark = Bounds::new(
            point(
                x + (key_width - px(MARK)) / 2.0,
                key_bottom - px(MARK + INSET),
            ),
            size(px(MARK), px(MARK)),
        );
        window.paint_quad(fill(mark, colors.accent).corner_radii(px(MARK / 2.0)));
    }
}
