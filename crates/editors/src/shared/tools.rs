//! Geometry and edit primitives used by the mouse tools.

use gpui::{Bounds, Pixels, Point, point, size};
use studio_core::{ClipSource, Tick};

use super::types::Item;

pub(super) fn rectangle(a: Point<Pixels>, b: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        point(a.x.min(b.x), a.y.min(b.y)),
        size((a.x - b.x).abs(), (a.y - b.y).abs()),
    )
}

pub(super) fn split(item: Item, at: Tick, frames_per_tick: f64) -> Option<(Item, Item)> {
    if at <= item.start() || at >= item.end() {
        return None;
    }
    let left_length = at.saturating_sub(item.start());
    let left = item.with_time(item.start(), left_length);
    let right = item.with_time(at, item.end().saturating_sub(at));
    let right = match right {
        Item::Clip { mut clip, row } => {
            match &mut clip.source {
                ClipSource::Pattern { offset, .. } | ClipSource::Automation { offset, .. } => {
                    *offset = offset.saturating_add(left_length);
                }
                ClipSource::Audio { offset_frames, .. } => {
                    *offset_frames = offset_frames
                        .saturating_add((left_length.0 as f64 * frames_per_tick).round() as u64);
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
            },
            muted: true,
        };
        let item = Item::Clip { clip, row: 0 };
        let (left, right) = split(item, Tick(50), 25.0).unwrap();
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
                        offset_frames: 512
                    },
                    ..clip
                },
                row: 0
            }
        );
        assert!(split(item, Tick(80), 25.0).is_none());
    }
}
