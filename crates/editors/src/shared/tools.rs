//! Geometry and edit primitives used by the mouse tools.

use gpui::{Bounds, Pixels, Point, point, size};
use studio_core::{Bpm, Tick, split_clip};

use super::types::Item;

pub(super) fn rectangle(a: Point<Pixels>, b: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        point(a.x.min(b.x), a.y.min(b.y)),
        size((a.x - b.x).abs(), (a.y - b.y).abs()),
    )
}

/// Cuts `item` at `at`. Clips split as [`split_clip`] does; a note keeps
/// its key and the right piece starts at `at`.
pub(super) fn split(
    item: Item,
    at: Tick,
    frames_per_tick: f64,
    tempo: Bpm,
) -> Option<(Item, Item)> {
    match item {
        Item::Clip { clip, row } => {
            split_clip(clip, at, frames_per_tick, tempo).map(|(left, right)| {
                (
                    Item::Clip { clip: left, row },
                    Item::Clip { clip: right, row },
                )
            })
        }
        Item::Note(note) => {
            let end = note.start.saturating_add(note.length);
            if at <= note.start || at >= end {
                return None;
            }
            // Each piece keeps the expression it had.
            let piece = |from: Tick, to: Tick| {
                let mut piece = note.clone();
                piece.start = from;
                piece.length = to.saturating_sub(from);
                piece.expr.curves =
                    note.expr.curves.as_ref().and_then(|curves| {
                        curves.slice(from.saturating_sub(note.start), piece.length)
                    });
                Item::Note(piece)
            };
            Some((piece(note.start, at), piece(at, end)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{
        ChannelId, Clip, ClipId, ClipSource, CurvePoint, ExpressionKind, Note, PlaylistTrackId,
    };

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
        let (left, right) = split(item.clone(), Tick(50), 25.0, Bpm(120.0)).unwrap();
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

    #[test]
    fn a_split_note_keeps_its_bend_on_both_sides() {
        let mut note = Note {
            id: studio_core::NoteId(1),
            start: Tick(10),
            length: Tick(100),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        };
        crate::piano_roll::curve_lane::draw(&mut note, ExpressionKind::Bend, Tick(10), 0.0);
        crate::piano_roll::curve_lane::draw(&mut note, ExpressionKind::Bend, Tick(110), 10.0);
        let (left, right) = split(Item::Note(note), Tick(50), 1.0, Bpm(120.0)).unwrap();
        let bend = |item: Item| match item {
            Item::Note(note) => note.expr.curves.unwrap().bend.clone(),
            Item::Clip { .. } => unreachable!("notes stay notes"),
        };
        let point = |at, value| CurvePoint {
            at: Tick(at),
            value,
        };
        assert_eq!(bend(left), [point(0, 0.0), point(40, 4.0)]);
        assert_eq!(bend(right), [point(0, 4.0), point(60, 10.0)]);
    }
}
