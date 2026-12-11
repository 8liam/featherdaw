//! Fade handles and curves on audio clips. Dragging a handle at a clip's
//! top corner sets its fade; the curve shows the gain the clip plays with,
//! crossfades included.

use gpui::{Bounds, ContentMask, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size};
use studio_core::{Clip, ClipFades, ClipSource, Tick, fade_gain};

use super::config::{
    CAPTION_HEIGHT, CLIP_MENU_INSET, CLIP_MENU_MIN_WIDTH, CLIP_MENU_SIZE, FADE_HANDLE_SIZE,
    FADE_HANDLE_SLOP, FADE_LINE_WIDTH, FADE_SHADE_ALPHA, FADE_STEP,
};

/// Which fade a handle sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FadeEdge {
    In,
    Out,
}

/// The clip with the `edge` fade moved so it ends at song tick `at`. The
/// fade stays inside the clip.
pub(crate) fn faded(mut clip: Clip, edge: FadeEdge, at: Tick) -> Clip {
    let end = clip.start.saturating_add(clip.length);
    if let ClipSource::Audio { audio, .. } = &mut clip.source {
        match edge {
            FadeEdge::In => audio.fade_in = at.saturating_sub(clip.start).min(clip.length),
            FadeEdge::Out => audio.fade_out = end.saturating_sub(at).min(clip.length),
        }
    }
    clip
}

/// The clip with the `edge` fade boundary moved by `delta` ticks, as a
/// handle drag does. A drag that does not move leaves the clip unchanged.
pub(crate) fn dragged(clip: Clip, edge: FadeEdge, delta: i128) -> Clip {
    let ClipSource::Audio { audio, .. } = clip.source else {
        return clip;
    };
    if delta == 0 {
        return clip;
    }
    let boundary = match edge {
        FadeEdge::In => clip.start.saturating_add(audio.fade_in),
        FadeEdge::Out => clip
            .start
            .saturating_add(clip.length)
            .saturating_sub(audio.fade_out),
    };
    let at = (i128::from(boundary.0) + delta).clamp(0, i128::from(u64::MAX)) as u64;
    faded(clip, edge, Tick(at))
}

/// Pixels of `ticks` in a clip drawn `bounds` wide.
fn width_of(ticks: Tick, clip: &Clip, bounds: Bounds<Pixels>) -> Pixels {
    if clip.length == Tick::ZERO {
        return px(0.0);
    }
    bounds.size.width * (ticks.0 as f64 / clip.length.0 as f64) as f32
}

/// Centers of the fade in and fade out handles. The fade in handle sits
/// right of the clip menu glyph when the fade is shorter than the glyph.
fn handle_centers(clip: &Clip, bounds: Bounds<Pixels>) -> Option<(Point<Pixels>, Point<Pixels>)> {
    let ClipSource::Audio { audio, .. } = clip.source else {
        return None;
    };
    if bounds.size.width < px(CLIP_MENU_MIN_WIDTH) {
        return None;
    }
    let half = px(FADE_HANDLE_SIZE / 2.0);
    let menu = px(CLIP_MENU_INSET * 2.0 + CLIP_MENU_SIZE);
    let y = bounds.top() + px(CLIP_MENU_INSET) + half;
    let fade_in =
        (bounds.left() + width_of(audio.fade_in, clip, bounds)).max(bounds.left() + menu + half);
    let fade_out =
        (bounds.right() - width_of(audio.fade_out, clip, bounds) - half).max(fade_in + half * 2.0);
    Some((
        point(fade_in, y),
        point(fade_out.min(bounds.right() - half), y),
    ))
}

/// The fade handle under `position`, if any.
pub(crate) fn hit(
    clip: &Clip,
    bounds: Bounds<Pixels>,
    position: Point<Pixels>,
) -> Option<FadeEdge> {
    let (fade_in, fade_out) = handle_centers(clip, bounds)?;
    if position.y > bounds.top() + px(CAPTION_HEIGHT) {
        return None;
    }
    let reach = px(FADE_HANDLE_SIZE / 2.0 + FADE_HANDLE_SLOP);
    let near = |center: Point<Pixels>| {
        (position.x - center.x).abs() <= reach && (position.y - center.y).abs() <= reach
    };
    // Fade out first: at the right edge it wins over the resize handle.
    if near(fade_out) {
        Some(FadeEdge::Out)
    } else if near(fade_in) {
        Some(FadeEdge::In)
    } else {
        None
    }
}

/// Shades the faded parts of the clip body, draws the gain curve over them
/// and the two handles in the caption strip.
pub(crate) fn paint(
    clip: &Clip,
    fades: ClipFades,
    bounds: Bounds<Pixels>,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if body.size.width <= px(0.0) || body.size.height <= px(0.0) {
        return;
    }
    window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
        let fade_in = width_of(fades.fade_in, clip, body);
        if fade_in > px(0.0) {
            curve(
                body,
                body.left(),
                fade_in,
                |t| fade_gain(fades.fade_in_curve, t),
                color,
                window,
            );
        }
        let fade_out = width_of(fades.fade_out, clip, body);
        if fade_out > px(0.0) {
            curve(
                body,
                body.right() - fade_out,
                fade_out,
                |t| fade_gain(fades.fade_out_curve, 1.0 - t),
                color,
                window,
            );
        }
    });
    if let Some((fade_in, fade_out)) = handle_centers(clip, bounds) {
        let half = px(FADE_HANDLE_SIZE / 2.0);
        for center in [fade_in, fade_out] {
            let handle = Bounds::new(center - point(half, half), size(half * 2.0, half * 2.0));
            if handle.intersects(&visible) {
                window.paint_quad(fill(handle, color));
            }
        }
    }
}

/// Shades above `gain` from `left` across `width` and strokes the curve.
fn curve(
    body: Bounds<Pixels>,
    left: Pixels,
    width: Pixels,
    gain: impl Fn(f32) -> f32,
    color: Hsla,
    window: &mut Window,
) {
    let at = |x: f32| {
        let t = x / f32::from(width);
        point(left + px(x), body.bottom() - body.size.height * gain(t))
    };
    let mut shade = PathBuilder::fill();
    let mut line = PathBuilder::stroke(px(FADE_LINE_WIDTH));
    shade.move_to(point(left, body.top()));
    let mut x = 0.0;
    let last = f32::from(width);
    loop {
        let here = at(x);
        shade.line_to(here);
        if x == 0.0 {
            line.move_to(here);
        } else {
            line.line_to(here);
        }
        if x >= last {
            break;
        }
        x = (x + FADE_STEP).min(last);
    }
    shade.line_to(point(left + width, body.top()));
    shade.close();
    if let Ok(path) = shade.build() {
        window.paint_path(path, color.opacity(FADE_SHADE_ALPHA));
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{AudioClipParams, ChannelId, ClipId, PlaylistTrackId};

    fn clip() -> Clip {
        Clip {
            id: ClipId(1),
            track: PlaylistTrackId(1),
            start: Tick(100),
            length: Tick(200),
            source: ClipSource::Audio {
                channel: ChannelId(1),
                offset_frames: 0,
                audio: AudioClipParams::default(),
            },
            muted: false,
        }
    }

    fn fades_of(clip: Clip) -> (Tick, Tick) {
        match clip.source {
            ClipSource::Audio { audio, .. } => (audio.fade_in, audio.fade_out),
            _ => unreachable!(),
        }
    }

    #[test]
    fn dragging_a_handle_sets_the_fade_within_the_clip() {
        assert_eq!(
            fades_of(faded(clip(), FadeEdge::In, Tick(148))),
            (Tick(48), Tick::ZERO)
        );
        assert_eq!(
            fades_of(faded(clip(), FadeEdge::Out, Tick(240))),
            (Tick::ZERO, Tick(60))
        );
        assert_eq!(
            fades_of(faded(clip(), FadeEdge::In, Tick(50))).0,
            Tick::ZERO
        );
        assert_eq!(
            fades_of(faded(clip(), FadeEdge::In, Tick(900))).0,
            Tick(200)
        );
        assert_eq!(fades_of(faded(clip(), FadeEdge::Out, Tick(0))).1, Tick(200));
    }

    #[test]
    fn a_drag_moves_the_fade_boundary_by_its_distance() {
        let start = faded(clip(), FadeEdge::In, Tick(124));
        assert_eq!(
            dragged(start, FadeEdge::In, 0),
            start,
            "a click changes nothing"
        );
        assert_eq!(fades_of(dragged(start, FadeEdge::In, 10)).0, Tick(34));
        assert_eq!(fades_of(dragged(start, FadeEdge::In, -100)).0, Tick::ZERO);
        let fresh = clip();
        assert_eq!(dragged(fresh, FadeEdge::Out, 0), fresh);
        assert_eq!(fades_of(dragged(fresh, FadeEdge::Out, -30)).1, Tick(30));
        assert_eq!(fades_of(dragged(fresh, FadeEdge::Out, 30)).1, Tick::ZERO);
    }

    #[test]
    fn handles_sit_in_the_caption_and_follow_the_fades() {
        let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(40.0)));
        let y = px(CLIP_MENU_INSET + FADE_HANDLE_SIZE / 2.0);
        assert_eq!(
            hit(&clip(), bounds, point(px(197.0), y)),
            Some(FadeEdge::Out)
        );
        let menu = CLIP_MENU_INSET * 2.0 + CLIP_MENU_SIZE + FADE_HANDLE_SIZE / 2.0;
        assert_eq!(hit(&clip(), bounds, point(px(menu), y)), Some(FadeEdge::In));
        assert_eq!(hit(&clip(), bounds, point(px(100.0), y)), None);
        assert_eq!(hit(&clip(), bounds, point(px(197.0), px(30.0))), None);
        let long = faded(clip(), FadeEdge::In, Tick(200));
        assert_eq!(hit(&long, bounds, point(px(100.0), y)), Some(FadeEdge::In));
    }
}
