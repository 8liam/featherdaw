//! The vertical scrollbar of the piano roll.

use gpui::{Bounds, Pixels, point, px, size};

use super::config::SCROLLBAR_MIN_THUMB;

/// Pixels the thumb can travel in `track`, for `content` pixels of rows.
fn travel(track: Bounds<Pixels>, content: f32) -> f32 {
    f32::from(track.size.height) - thumb_length(track, content)
}

fn thumb_length(track: Bounds<Pixels>, content: f32) -> f32 {
    let height = f32::from(track.size.height);
    (height * height / content.max(1.0))
        .max(SCROLLBAR_MIN_THUMB)
        .min(height)
}

/// The thumb in `track` when `content` pixels of rows are scrolled by
/// `scroll`, or `None` while all of them show.
pub(crate) fn thumb(track: Bounds<Pixels>, content: f32, scroll: f32) -> Option<Bounds<Pixels>> {
    let room = content - f32::from(track.size.height);
    if track.size.height <= px(0.0) || room <= 0.0 {
        return None;
    }
    let share = (scroll / room).clamp(0.0, 1.0);
    let top = track.top() + px(travel(track, content) * share);
    Some(Bounds::new(
        point(track.left(), top),
        size(track.size.width, px(thumb_length(track, content))),
    ))
}

/// How far the rows scroll when the thumb moves by `delta` pixels.
pub(crate) fn scroll_by(track: Bounds<Pixels>, content: f32, delta: f32) -> f32 {
    let travel = travel(track, content);
    if travel <= 0.0 {
        return 0.0;
    }
    delta * (content - f32::from(track.size.height)).max(0.0) / travel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_follows_the_scroll_from_end_to_end() {
        let track = Bounds::new(point(px(5.0), px(10.0)), size(px(16.0), px(400.0)));
        let content = 1600.0;
        let top = thumb(track, content, 0.0).unwrap();
        assert_eq!((top.top(), top.size.height), (track.top(), px(100.0)));
        let end = thumb(track, content, 1200.0).unwrap();
        assert_eq!(end.bottom(), track.bottom());
        assert_eq!(scroll_by(track, content, 300.0), 1200.0);
        assert!(thumb(track, 400.0, 0.0).is_none());
    }
}
