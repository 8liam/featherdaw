//! Geometry and edit primitives used by the mouse tools.

use gpui::{Bounds, Pixels, Point, point, size};
use studio_core::{Bpm, ClipSource, Tick, stretched_frames};

use super::types::Item;

pub(super) fn rectangle(a: Point<Pixels>, b: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        point(a.x.min(b.x), a.y.min(b.y)),
        size((a.x - b.x).abs(), (a.y - b.y).abs()),
    )
}

/// Cuts `item` at `at`. An audio clip's right piece starts later in the
/// sample, by the frames the left piece plays at `tempo`; the left piece
/// keeps the fade in and the right piece the fade out.
pub(super) fn split(
    item: Item,
    at: Tick,
    frames_per_tick: f64,
    tempo: Bpm,
) -> Option<(Item, Item)> {
    if at <= item.start() || at >= item.end() {
        return None;
    }
    let left_length = at.saturating_sub(item.start());
    let mut left = item.with_time(item.start(), left_length);
    if let Item::Clip { clip, .. } = &mut left
        && let ClipSource::Audio { audio, .. } = &mut clip.source
    {
        audio.fade_out = Tick::ZERO;
        audio.fade_in = audio.fade_in.min(left_length);
    }
    let right = item.with_time(at, item.end().saturating_sub(at));
    let right = match right {
        Item::Clip { mut clip, row } => {
            let length = clip.length;
            match &mut clip.source {
                ClipSource::Pattern { offset, .. } | ClipSource::Automation { offset, .. } => {
                    *offset = offset.saturating_add(left_length);
                }
                ClipSource::Audio {
                    offset_frames,
                    audio,
                    ..
                } => {
                    let frames =
                        stretched_frames(left_length, frames_per_tick, audio.time_ratio(tempo));
                    *offset_frames = offset_frames.saturating_add(frames.round() as u64);
                    audio.fade_in = Tick::ZERO;
                    audio.fade_out = audio.fade_out.min(length);
                }
            }
            Item::Clip { clip, row }
        }
        note => note,
    };
    Some((left, right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{ChannelId, Clip, ClipId, PlaylistTrackId};

    #[test]
    fn slicing_audio_advances_only_the_right_source_offset() {
        let clip = Clip {
            id: ClipId(1),
            track: PlaylistTrackId(2),
            start: Tick(30),
            length: Tick(50),
            source: ClipSource::Audio {
                channel: ChannelId(3),
                offset_frames: 12,
                audio: Default::default(),
            },
            muted: true,
        };
        let item = Item::Clip { clip, row: 0 };
        let (left, right) = split(item, Tick(50), 25.0, Bpm(120.0)).unwrap();
        assert_eq!(
            left,
            Item::Clip {
                clip: Clip {
                    length: Tick(20),
                    ..clip
                },
                row: 0
            }
        );
        assert_eq!(
            right,
            Item::Clip {
                clip: Clip {
                    start: Tick(50),
                    length: Tick(30),
                    source: ClipSource::Audio {
                        channel: ChannelId(3),
                        offset_frames: 512,
                        audio: Default::default(),
                    },
                    ..clip
                },
                row: 0
            }
        );
        assert!(split(item, Tick(80), 25.0, Bpm(120.0)).is_none());
    }

    #[test]
    fn slicing_a_stretched_audio_clip_splits_the_fades_and_scales_the_offset() {
        use studio_core::{AudioClipParams, ClipStretch};

        let audio = AudioClipParams {
            fade_in: Tick(10),
            fade_out: Tick(15),
            stretch: ClipStretch::Ratio { ppm: 2_000_000 },
            ..AudioClipParams::default()
        };
        let clip = Clip {
            id: ClipId(1),
            track: PlaylistTrackId(2),
            start: Tick(0),
            length: Tick(100),
            source: ClipSource::Audio {
                channel: ChannelId(3),
                offset_frames: 0,
                audio,
            },
            muted: false,
        };
        let (left, right) = split(Item::Clip { clip, row: 0 }, Tick(40), 10.0, Bpm(120.0)).unwrap();
        let params = |item: Item| match item {
            Item::Clip {
                clip:
                    Clip {
                        source:
                            ClipSource::Audio {
                                offset_frames,
                                audio,
                                ..
                            },
                        ..
                    },
                ..
            } => Some((offset_frames, audio)),
            _ => None,
        };
        let (left_offset, left_audio) = params(left).unwrap();
        let (right_offset, right_audio) = params(right).unwrap();
        assert_eq!(left_offset, 0);
        assert_eq!(
            (left_audio.fade_in, left_audio.fade_out),
            (Tick(10), Tick::ZERO)
        );
        // 40 ticks of a clip stretched twice as long cover 200 sample frames.
        assert_eq!(right_offset, 200);
        assert_eq!(
            (right_audio.fade_in, right_audio.fade_out),
            (Tick::ZERO, Tick(15))
        );
    }
}
