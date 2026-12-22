//! Gain handle of an audio clip: a bar in the middle of the clip's top edge,
//! under the caption. Dragging it up or down changes the clip gain; a double
//! click resets it.

use gpui::{Bounds, ContentMask, Hsla, Pixels, Point, Window, fill, point, px, size};
use studio_core::{
    CLIP_GAIN_MILLIBELS_MAX, CLIP_GAIN_MILLIBELS_MIN, Clip, ClipSource, MILLIBELS_PER_DB,
};

use super::config::{
    CAPTION_HEIGHT, GAIN_DRAG_STEP, GAIN_HANDLE_HEIGHT, GAIN_HANDLE_INSET, GAIN_HANDLE_MIN_CLIP,
    GAIN_HANDLE_SLOP, GAIN_HANDLE_WIDTH, GAIN_LABEL_HEIGHT, GAIN_LABEL_MIN_CLIP, GAIN_PER_PIXEL,
};

/// Where the handle is drawn, for audio clips with room for it.
fn handle(clip: &Clip, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
    let room = bounds.size.width >= px(GAIN_HANDLE_MIN_CLIP)
        && bounds.size.height >= px(CAPTION_HEIGHT + GAIN_HANDLE_HEIGHT + GAIN_HANDLE_INSET * 2.0);
    (room && matches!(clip.source, ClipSource::Audio { .. })).then(|| {
        Bounds::new(
            point(
                bounds.center().x - px(GAIN_HANDLE_WIDTH / 2.0),
                bounds.top() + px(CAPTION_HEIGHT + GAIN_HANDLE_INSET),
            ),
            size(px(GAIN_HANDLE_WIDTH), px(GAIN_HANDLE_HEIGHT)),
        )
    })
}

/// Whether `position` grabs the gain handle.
pub(crate) fn hit(clip: &Clip, bounds: Bounds<Pixels>, position: Point<Pixels>) -> bool {
    handle(clip, bounds)
        .is_some_and(|handle| handle.dilate(px(GAIN_HANDLE_SLOP)).contains(&position))
}

/// The clip with its gain changed by a drag of `up` pixels.
pub(crate) fn dragged(mut clip: Clip, up: f32) -> Clip {
    if let ClipSource::Audio { audio, .. } = &mut clip.source {
        let steps = (up * GAIN_PER_PIXEL / GAIN_DRAG_STEP).round();
        let gain = f32::from(audio.gain_millibels) + steps * GAIN_DRAG_STEP;
        audio.gain_millibels = gain.clamp(
            f32::from(CLIP_GAIN_MILLIBELS_MIN),
            f32::from(CLIP_GAIN_MILLIBELS_MAX),
        ) as i16;
    }
    clip
}

/// The clip at 0 dB.
pub(crate) fn reset(mut clip: Clip) -> Clip {
    if let ClipSource::Audio { audio, .. } = &mut clip.source {
        audio.gain_millibels = 0;
    }
    clip
}

/// Draws the handle.
pub(crate) fn paint(
    clip: &Clip,
    bounds: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if let Some(handle) = handle(clip, bounds) {
        window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
            window.paint_quad(fill(handle, color).corner_radii(px(GAIN_HANDLE_HEIGHT / 2.0)));
        });
    }
}

/// The gain readout and its place at the bottom of the clip body, for a
/// clip whose gain is not 0 dB.
pub(crate) fn label(clip: &Clip, visible: Bounds<Pixels>) -> Option<(String, Bounds<Pixels>)> {
    let ClipSource::Audio { audio, .. } = clip.source else {
        return None;
    };
    let room = visible.size.width >= px(GAIN_LABEL_MIN_CLIP)
        && visible.size.height >= px(GAIN_LABEL_HEIGHT);
    (audio.gain_millibels != 0 && room).then(|| {
        (
            format!(
                "{:+.1} dB",
                f32::from(audio.gain_millibels) / MILLIBELS_PER_DB
            ),
            Bounds::new(
                point(visible.left(), visible.bottom() - px(GAIN_LABEL_HEIGHT)),
                size(visible.size.width, px(GAIN_LABEL_HEIGHT)),
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{AudioClipParams, ChannelId, ClipId, PlaylistTrackId, Tick};

    fn clip() -> Clip {
        Clip {
            id: ClipId(1),
            track: PlaylistTrackId(1),
            start: Tick(0),
            length: Tick(384),
            source: ClipSource::Audio {
                channel: ChannelId(1),
                offset_frames: 0,
                audio: AudioClipParams::default(),
            },
            muted: false,
        }
    }

    fn gain_of(clip: Clip) -> i16 {
        match clip.source {
            ClipSource::Audio { audio, .. } => audio.gain_millibels,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_drag_up_raises_the_gain_and_a_reset_clears_it() {
        let louder = dragged(clip(), 20.0);
        assert_eq!(gain_of(louder), 400);
        assert_eq!(gain_of(dragged(louder, -20.0)), 0);
        assert_eq!(gain_of(dragged(clip(), 10_000.0)), CLIP_GAIN_MILLIBELS_MAX);
        assert_eq!(gain_of(reset(louder)), 0);
        assert_eq!(dragged(clip(), 0.0), clip());
    }

    #[test]
    fn the_handle_sits_under_the_caption_on_clips_with_room() {
        let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(60.0)));
        let y = px(CAPTION_HEIGHT + GAIN_HANDLE_INSET + 1.0);
        assert!(hit(&clip(), bounds, point(px(100.0), y)));
        assert!(!hit(&clip(), bounds, point(px(60.0), y)));
        assert!(!hit(&clip(), bounds, point(px(100.0), px(50.0))));
        let narrow = Bounds::new(point(px(0.0), px(0.0)), size(px(30.0), px(60.0)));
        assert!(!hit(&clip(), narrow, point(px(15.0), y)));
    }

    #[test]
    fn the_readout_shows_only_a_changed_gain() {
        let visible = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(40.0)));
        assert!(label(&clip(), visible).is_none());
        let (text, _) = label(&dragged(clip(), -15.0), visible).unwrap();
        assert_eq!(text, "-3.0 dB");
    }
}
