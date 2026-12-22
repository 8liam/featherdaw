//! Edge dragging: which edge of an item the pointer grabs and what the item
//! becomes when that edge moves.

use gpui::{Bounds, Pixels, px};
use studio_core::{Bpm, ClipSource, PatternId, Tick, stretched_frames};

use super::config::{RESIZE_END_SHARE, RESIZE_HANDLE, RESIZE_START_HANDLE, RESIZE_START_MIN_WIDTH};
use super::types::Item;

/// The edge of a note or clip that a drag moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResizeEdge {
    Start,
    End,
}

/// The edge of an item drawn at `bounds` under `x`. Narrow items have no
/// start handle, so there is room left to grab and move them.
pub(crate) fn edge_at(bounds: Bounds<Pixels>, x: Pixels) -> Option<ResizeEdge> {
    let width = bounds.size.width;
    if x >= bounds.right() - px(RESIZE_HANDLE).min(width * RESIZE_END_SHARE) {
        Some(ResizeEdge::End)
    } else if width >= px(RESIZE_START_MIN_WIDTH) && x < bounds.left() + px(RESIZE_START_HANDLE) {
        Some(ResizeEdge::Start)
    } else {
        None
    }
}

/// What moving a clip's start needs to keep its content in place.
pub(crate) struct ContentScale<F> {
    pub(crate) frames_per_tick: f64,
    pub(crate) tempo: Bpm,
    /// Loop length of a pattern.
    pub(crate) pattern_length: F,
}

/// `item` with `edge` moved by `delta` ticks, no shorter than `min` unless it
/// already was. Moving the start keeps a clip's content in place. Patterns
/// loop, so they grow left without limit; audio and automation stop at the
/// start of their source.
pub(crate) fn resized<F: Fn(PatternId) -> Tick>(
    item: Item,
    edge: ResizeEdge,
    delta: i128,
    min: Tick,
    scale: &ContentScale<F>,
) -> Item {
    let min = min.min(item.length()).max(Tick(1));
    match edge {
        ResizeEdge::End => {
            let end = shifted(item.end(), delta).max(item.start().saturating_add(min));
            let start = item.start();
            item.with_time(start, end.saturating_sub(start))
        }
        ResizeEdge::Start => {
            let start = shifted(item.start(), delta)
                .min(item.end().saturating_sub(min))
                .max(earliest_start(&item, scale));
            let (from, end) = (item.start(), item.end());
            match item.with_time(start, end.saturating_sub(start)) {
                Item::Clip { mut clip, row } => {
                    clip.source = trimmed(clip.source, from, start, scale);
                    Item::Clip { clip, row }
                }
                Item::Note(mut note) => {
                    // The expression stays where it was in the pattern.
                    note.expr.curves = note.expr.curves.and_then(|curves| {
                        if start >= from {
                            curves.slice(start.saturating_sub(from), note.length)
                        } else {
                            curves.delayed(from.saturating_sub(start))
                        }
                    });
                    Item::Note(note)
                }
            }
        }
    }
}

fn shifted(tick: Tick, delta: i128) -> Tick {
    Tick((i128::from(tick.0) + delta).clamp(0, i128::from(u64::MAX)) as u64)
}

fn earliest_start<F>(item: &Item, scale: &ContentScale<F>) -> Tick {
    let Item::Clip { clip, .. } = item else {
        return Tick::ZERO;
    };
    let hidden = match clip.source {
        ClipSource::Pattern { .. } => return Tick::ZERO,
        ClipSource::Automation { offset, .. } => offset,
        ClipSource::Audio {
            offset_frames,
            audio,
            ..
        } => {
            let frames = stretched_frames(
                Tick(1),
                scale.frames_per_tick,
                audio.time_ratio(scale.tempo),
            );
            Tick((offset_frames as f64 / frames) as u64)
        }
    };
    clip.start.saturating_sub(hidden)
}

/// `source` with its offset moved by as much as the clip start moved.
fn trimmed<F: Fn(PatternId) -> Tick>(
    source: ClipSource,
    from: Tick,
    to: Tick,
    scale: &ContentScale<F>,
) -> ClipSource {
    let delta = i128::from(to.0) - i128::from(from.0);
    match source {
        ClipSource::Pattern { pattern, offset } => {
            let moved = i128::from(offset.0) + delta;
            let offset = if moved < 0 {
                let length = (scale.pattern_length)(pattern).max(Tick(1));
                Tick(moved.rem_euclid(i128::from(length.0)) as u64)
            } else {
                shifted(offset, delta)
            };
            ClipSource::Pattern { pattern, offset }
        }
        ClipSource::Automation { automation, offset } => ClipSource::Automation {
            automation,
            offset: shifted(offset, delta),
        },
        ClipSource::Audio {
            channel,
            offset_frames,
            audio,
        } => {
            let distance = Tick(from.0.abs_diff(to.0));
            let frames = stretched_frames(
                distance,
                scale.frames_per_tick,
                audio.time_ratio(scale.tempo),
            )
            .round() as u64;
            ClipSource::Audio {
                channel,
                offset_frames: if delta < 0 {
                    offset_frames.saturating_sub(frames)
                } else {
                    offset_frames.saturating_add(frames)
                },
                audio,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};
    use studio_core::{AutomationId, ChannelId, Clip, ClipId, PlaylistTrackId};

    const BAR: Tick = Tick(384);

    fn clip(source: ClipSource) -> Item {
        Item::Clip {
            clip: Clip {
                id: ClipId(1),
                track: PlaylistTrackId(1),
                start: Tick(768),
                length: BAR,
                source,
                muted: false,
            },
            row: 0,
        }
    }

    fn drag(item: &Item, edge: ResizeEdge, delta: i128) -> (u64, u64, ClipSource) {
        let scale = ContentScale {
            frames_per_tick: 10.0,
            tempo: Bpm(120.0),
            pattern_length: |_| BAR,
        };
        match resized(item.clone(), edge, delta, Tick(24), &scale) {
            Item::Clip { clip, .. } => (clip.start.0, clip.length.0, clip.source),
            Item::Note(_) => unreachable!("clips stay clips"),
        }
    }

    fn pattern(offset: u64) -> ClipSource {
        ClipSource::Pattern {
            pattern: PatternId(1),
            offset: Tick(offset),
        }
    }

    #[test]
    fn narrow_items_keep_room_to_move_and_have_no_start_handle() {
        let at = |width: f32, x: f32| {
            edge_at(
                Bounds::new(point(px(100.0), px(0.0)), size(px(width), px(14.0))),
                px(100.0 + x),
            )
        };
        assert_eq!(at(80.0, 1.0), Some(ResizeEdge::Start));
        assert_eq!(at(80.0, 40.0), None);
        assert_eq!(at(80.0, 79.0), Some(ResizeEdge::End));
        assert_eq!(at(10.0, 1.0), None);
        assert_eq!(at(10.0, 5.0), None);
        assert_eq!(at(10.0, 7.0), Some(ResizeEdge::End));
    }

    #[test]
    fn the_end_grows_and_stops_at_the_shortest_length() {
        let item = clip(pattern(0));
        assert_eq!(drag(&item, ResizeEdge::End, 384), (768, 768, pattern(0)));
        assert_eq!(drag(&item, ResizeEdge::End, -9_000), (768, 24, pattern(0)));
    }

    #[test]
    fn the_start_keeps_pattern_content_in_place_and_wraps_the_loop() {
        let item = clip(pattern(0));
        assert_eq!(drag(&item, ResizeEdge::Start, 96), (864, 288, pattern(96)));
        assert_eq!(
            drag(&item, ResizeEdge::Start, -96),
            (672, 480, pattern(288))
        );
        assert_eq!(drag(&item, ResizeEdge::Start, 9_000).1, 24);
    }

    #[test]
    fn audio_and_automation_stop_at_the_start_of_their_source() {
        let audio = |offset_frames| ClipSource::Audio {
            channel: ChannelId(1),
            offset_frames,
            audio: Default::default(),
        };
        assert_eq!(
            drag(&clip(audio(500)), ResizeEdge::Start, -96),
            (718, 434, audio(0))
        );
        assert_eq!(
            drag(&clip(audio(0)), ResizeEdge::Start, 96),
            (864, 288, audio(960))
        );
        let automation = |offset| ClipSource::Automation {
            automation: AutomationId(1),
            offset: Tick(offset),
        };
        assert_eq!(
            drag(&clip(automation(48)), ResizeEdge::Start, -96),
            (720, 432, automation(0))
        );
    }
}
