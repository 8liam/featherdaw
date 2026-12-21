//! Clip splitting and FL Studio's clip menu "Chop".

use crate::audio_clip::stretched_frames;
use crate::config::MAX_CHOP_PIECES;
use crate::project::{Clip, ClipSource};
use crate::time::{
    Bpm, Tick, TimeSignature, ticks_per_bar, ticks_per_signature_beat, ticks_per_step,
};

/// The grid "Chop" cuts a clip on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChopGrid {
    /// Every bar.
    Bar,
    /// Every beat of the time signature.
    Beat,
    /// Every step (a sixteenth in 4/4).
    Step,
}

impl ChopGrid {
    /// Every grid choice, in menu order.
    pub const ALL: [Self; 3] = [Self::Bar, Self::Beat, Self::Step];

    /// The grid spacing in `signature`.
    pub fn ticks(self, signature: TimeSignature) -> Tick {
        match self {
            Self::Bar => ticks_per_bar(signature),
            Self::Beat => ticks_per_signature_beat(signature),
            Self::Step => ticks_per_step(),
        }
    }
}

/// Cuts `clip` at song tick `at`. The right piece keeps the id; give it a
/// new one before adding it. An audio clip's right piece starts later in
/// the sample by the frames the left piece plays; the left piece keeps the
/// fade in and the right piece the fade out.
pub fn split_clip(clip: Clip, at: Tick, frames_per_tick: f64, tempo: Bpm) -> Option<(Clip, Clip)> {
    let end = clip.start.saturating_add(clip.length);
    if at <= clip.start || at >= end {
        return None;
    }
    let left_length = at.saturating_sub(clip.start);
    let mut left = Clip {
        length: left_length,
        ..clip
    };
    if let ClipSource::Audio { audio, .. } = &mut left.source {
        audio.fade_out = Tick::ZERO;
        audio.fade_in = audio.fade_in.min(left_length);
    }
    let mut right = Clip {
        start: at,
        length: end.saturating_sub(at),
        ..clip
    };
    let length = right.length;
    match &mut right.source {
        ClipSource::Pattern { offset, .. } | ClipSource::Automation { offset, .. } => {
            *offset = offset.saturating_add(left_length);
        }
        ClipSource::Audio {
            offset_frames,
            audio,
            ..
        } => {
            let frames = stretched_frames(left_length, frames_per_tick, audio.time_ratio(tempo));
            *offset_frames = offset_frames.saturating_add(frames.round() as u64);
            audio.fade_in = Tick::ZERO;
            audio.fade_out = audio.fade_out.min(length);
        }
    }
    Some((left, right))
}

/// The song ticks inside `clip` that land on multiples of `every`, so the
/// pieces line up with the playlist grid. Empty when `every` is zero or the
/// clip would need more than `MAX_CHOP_PIECES` pieces.
pub fn chop_points(clip: &Clip, every: Tick) -> Vec<Tick> {
    if every.0 == 0 {
        return Vec::new();
    }
    let end = clip.start.saturating_add(clip.length).0;
    let first = (clip.start.0 / every.0 + 1).saturating_mul(every.0);
    if first >= end || (end - first) / every.0 >= MAX_CHOP_PIECES {
        return Vec::new();
    }
    (first..end).step_by(every.0 as usize).map(Tick).collect()
}

/// `clip` cut at every grid line inside it, left to right. Every piece
/// keeps `clip`'s id; give all but one a new id before adding them.
pub fn chop_clip(clip: Clip, every: Tick, frames_per_tick: f64, tempo: Bpm) -> Vec<Clip> {
    let mut pieces = Vec::new();
    let mut rest = clip;
    for at in chop_points(&clip, every) {
        if let Some((left, right)) = split_clip(rest, at, frames_per_tick, tempo) {
            pieces.push(left);
            rest = right;
        }
    }
    pieces.push(rest);
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ChannelId, ClipId, PatternId, PlaylistTrackId};

    fn clip(start: u64, length: u64, source: ClipSource) -> Clip {
        Clip {
            id: ClipId(1),
            track: PlaylistTrackId(2),
            start: Tick(start),
            length: Tick(length),
            source,
            muted: false,
        }
    }

    #[test]
    fn chopping_a_pattern_clip_follows_the_grid_and_the_offset() {
        let source = ClipSource::Pattern {
            pattern: PatternId(3),
            offset: Tick(10),
        };
        let pieces = chop_clip(clip(50, 250, source), Tick(100), 1.0, Bpm(120.0));
        let spans: Vec<(u64, u64)> = pieces.iter().map(|c| (c.start.0, c.length.0)).collect();
        assert_eq!(spans, [(50, 50), (100, 100), (200, 100)]);
        let offsets: Vec<u64> = pieces
            .iter()
            .map(|c| match c.source {
                ClipSource::Pattern { offset, .. } => offset.0,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(offsets, [10, 60, 160]);
    }

    #[test]
    fn chop_points_skip_edges_and_huge_counts() {
        let source = ClipSource::Automation {
            automation: crate::ids::AutomationId(1),
            offset: Tick::ZERO,
        };
        assert!(chop_points(&clip(0, 100, source), Tick(100)).is_empty());
        assert!(chop_points(&clip(0, 100, source), Tick::ZERO).is_empty());
        assert!(chop_points(&clip(0, u64::MAX / 2, source), Tick(1)).is_empty());
        assert_eq!(
            chop_points(&clip(0, 250, source), Tick(100)),
            [Tick(100), Tick(200)]
        );
    }

    #[test]
    fn chopping_audio_advances_the_frames_and_splits_fades() {
        let audio = crate::audio_clip::AudioClipParams {
            fade_in: Tick(30),
            fade_out: Tick(30),
            ..Default::default()
        };
        let source = ClipSource::Audio {
            channel: ChannelId(4),
            offset_frames: 5,
            audio,
        };
        let pieces = chop_clip(clip(0, 200, source), Tick(100), 2.0, Bpm(120.0));
        assert_eq!(pieces.len(), 2);
        let ClipSource::Audio {
            offset_frames,
            audio,
            ..
        } = pieces[1].source
        else {
            unreachable!()
        };
        assert_eq!(offset_frames, 205);
        assert_eq!(audio.fade_in, Tick::ZERO);
        assert_eq!(audio.fade_out, Tick(30));
        let ClipSource::Audio { audio, .. } = pieces[0].source else {
            unreachable!()
        };
        assert_eq!((audio.fade_in, audio.fade_out), (Tick(30), Tick::ZERO));
    }
}
