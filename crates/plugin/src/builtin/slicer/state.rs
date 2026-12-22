//! The Loop Slicer's saved state: the loop file and where its slices start.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::sample_kit::reference;
use super::super::sampler::sample_file;
use super::config::{BLOB_VERSION, MAX_KEY, MAX_SLICES};
use crate::StateBlob;

/// A loop and how it is sliced, saved as the processor's JSON blob.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlicerLoop {
    /// Format version of the blob.
    #[serde(default = "version")]
    pub version: u32,
    /// The loop file: a `pack:/` reference or an absolute path.
    pub path: String,
    /// Frames per second of the loop file.
    pub sample_rate: u32,
    /// Length of the loop in frames.
    pub frames: u64,
    /// First frame of each slice, ascending, each below `frames`. Slice `n`
    /// plays on base key + n and ends where slice `n + 1` starts, unless
    /// `keys` or `ends` say otherwise.
    pub starts: Vec<u64>,
    /// Frame after each slice, for slices that stop before the next one or
    /// overlap it. Empty when every slice runs until the next starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<u64>,
    /// Which keys play which slices. Empty for slice n on base key + n.
    /// The first entry of a slice is its home key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<SliceKey>,
}

/// One key of a slicer's key map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SliceKey {
    /// Semitones from the base key, so the base key moves the whole map.
    pub offset: i8,
    /// Slice the key plays, from 0.
    pub slice: u8,
    /// Repitch in cents, on top of the slice's own pitch.
    #[serde(default)]
    pub cents: i32,
}

fn version() -> u32 {
    BLOB_VERSION
}

impl SlicerLoop {
    /// A loop at `path` cut at `starts`. Starts are sorted, deduplicated,
    /// kept below `frames` and capped at the slice limit; an empty list
    /// becomes one slice at frame 0.
    pub fn new(path: &Path, sample_rate: u32, frames: u64, starts: &[u64]) -> Self {
        let mut starts: Vec<u64> = starts
            .iter()
            .copied()
            .filter(|start| *start < frames)
            .collect();
        starts.sort_unstable();
        starts.dedup();
        starts.truncate(MAX_SLICES);
        if starts.is_empty() {
            starts.push(0);
        }
        Self {
            version: BLOB_VERSION,
            path: reference(path),
            sample_rate,
            frames,
            starts,
            ends: Vec::new(),
            keys: Vec::new(),
        }
    }

    /// This loop cut into `spans`, each a first frame and the frame after
    /// the last, on chromatic keys. Spans are sorted by start; one that is
    /// empty or shares another's start is left out.
    pub fn with_spans(&self, spans: &[(u64, u64)]) -> Self {
        let mut spans: Vec<(u64, u64)> = spans
            .iter()
            .map(|(start, end)| (*start, (*end).min(self.frames)))
            .filter(|(start, end)| start < end)
            .collect();
        spans.sort_unstable();
        spans.dedup_by_key(|(start, _)| *start);
        spans.truncate(MAX_SLICES);
        let starts: Vec<u64> = spans.iter().map(|(start, _)| *start).collect();
        let mut cut = self.recut(&starts);
        if !spans.is_empty() {
            cut.set_ends(spans.into_iter().map(|(_, end)| end).collect());
        }
        cut
    }

    /// This loop cut at other `starts`. A slice that stays keeps its own end,
    /// up to a new marker before it. The key map stays while at most one
    /// marker moves; otherwise the slices go back to chromatic keys.
    pub fn with_starts(&self, starts: &[u64]) -> Self {
        let mut cut = self.recut(starts);
        let moved = one_marker_moved(&self.starts, &cut.starts);
        if !self.ends.is_empty() {
            let ends = (0..cut.starts.len())
                .map(|index| {
                    let old = if moved {
                        Some(index)
                    } else {
                        self.starts.binary_search(&cut.starts[index]).ok()
                    };
                    self.kept_end(old, cut.starts[index], cut.slice_end(index))
                })
                .collect();
            cut.set_ends(ends);
        }
        if moved {
            cut.keys.clone_from(&self.keys);
        }
        cut
    }

    /// The end of slice `old` for a slice that now starts at `start` with
    /// the next marker at `next`: its own end when it had one that fits.
    fn kept_end(&self, old: Option<usize>, start: u64, next: u64) -> u64 {
        let Some(old) = old else { return next };
        let end = self.slice_end(old);
        let old_next = self.starts.get(old + 1).copied().unwrap_or(self.frames);
        if end == old_next || end <= start {
            next
        } else if old_next == next {
            end
        } else {
            end.min(next)
        }
    }

    fn recut(&self, starts: &[u64]) -> Self {
        let mut cut = Self::new(Path::new(&self.path), self.sample_rate, self.frames, starts);
        cut.path.clone_from(&self.path);
        cut
    }

    /// Saves `ends`, or nothing when they are where the next slices start.
    fn set_ends(&mut self, ends: Vec<u64>) {
        let plain = (0..self.starts.len()).all(|index| ends[index] == self.slice_end(index));
        self.ends = if plain { Vec::new() } else { ends };
    }

    /// The key that plays `slice` at `cents` over its home pitch, for a
    /// slicer whose base key is `base`. `None` when no such key is mapped
    /// or it lies outside the MIDI range.
    pub fn key_of(&self, base: u8, slice: usize, cents: i32) -> Option<u8> {
        let offset = if self.keys.is_empty() {
            (cents == 0 && slice < self.starts.len()).then_some(slice as i32)?
        } else {
            let home = self.home(slice)?;
            let found = self
                .keys
                .iter()
                .find(|key| usize::from(key.slice) == slice && key.cents == home.cents + cents)?;
            i32::from(found.offset)
        };
        midi_key(i32::from(base) + offset)
    }

    /// `key_of`, mapping a free key when there is none yet: the lowest one
    /// above the map, then any other. `None` when all 128 keys are taken.
    pub fn map_key(&mut self, base: u8, slice: usize, cents: i32) -> Option<u8> {
        if let Some(key) = self.key_of(base, slice, cents) {
            return Some(key);
        }
        if self.keys.is_empty() {
            self.keys = (0..self.starts.len())
                .filter_map(|slice| {
                    midi_key(i32::from(base) + slice as i32)?;
                    Some(SliceKey {
                        offset: slice as i8,
                        slice: slice as u8,
                        cents: 0,
                    })
                })
                .collect();
        }
        let home = self.home(slice)?.cents;
        let offset = self.free_offset(base)?;
        self.keys.push(SliceKey {
            offset,
            slice: slice as u8,
            cents: home + cents,
        });
        midi_key(i32::from(base) + i32::from(offset))
    }

    fn home(&self, slice: usize) -> Option<SliceKey> {
        self.keys
            .iter()
            .find(|key| usize::from(key.slice) == slice)
            .copied()
    }

    fn free_offset(&self, base: u8) -> Option<i8> {
        let base = i32::from(base);
        let above = self
            .keys
            .iter()
            .map(|key| i32::from(key.offset) + 1)
            .max()
            .unwrap_or(0);
        (above..=MAX_KEY - base)
            .chain((-base..above).rev())
            .filter_map(|offset| i8::try_from(offset).ok())
            .find(|offset| self.keys.iter().all(|key| key.offset != *offset))
    }

    /// The loop file with a `pack:/` reference resolved, or `None` when the
    /// pack file is missing.
    pub fn file(&self) -> Option<PathBuf> {
        sample_file(&StateBlob(self.path.as_bytes().to_vec()))
    }

    /// The loop saved in `blob`, or `None` for an empty or unreadable blob.
    pub fn from_blob(blob: &StateBlob) -> Option<Self> {
        let parsed: Self = serde_json::from_slice(&blob.0).ok()?;
        (parsed.sample_rate > 0 && parsed.frames > 0 && !parsed.starts.is_empty()).then_some(parsed)
    }

    /// The JSON blob for this loop.
    pub fn blob(&self) -> StateBlob {
        // Serializing plain strings and integers cannot fail.
        StateBlob(serde_json::to_vec(self).unwrap_or_default())
    }

    /// First frame after slice `index`.
    pub fn slice_end(&self, index: usize) -> u64 {
        self.ends
            .get(index)
            .or(self.starts.get(index + 1))
            .copied()
            .unwrap_or(self.frames)
    }

    /// The loop's file name, for display.
    pub fn file_name(&self) -> String {
        Path::new(&self.path).file_name().map_or_else(
            || self.path.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

/// Which slice of `old` each slice of `new` takes its settings from. One
/// moved marker keeps every slice in its place. Otherwise a slice follows
/// the old slice its start falls in, so both halves of a split keep the
/// settings and a removed slice takes its own away.
pub fn slice_sources(old: &[u64], new: &[u64]) -> Vec<usize> {
    if one_marker_moved(old, new) {
        return (0..new.len()).collect();
    }
    new.iter()
        .map(|start| old.partition_point(|at| at <= start).saturating_sub(1))
        .collect()
}

/// Whether `new` is `old` with at most one marker elsewhere.
fn one_marker_moved(old: &[u64], new: &[u64]) -> bool {
    old.len() == new.len() && old.iter().zip(new).filter(|(a, b)| a != b).count() <= 1
}

fn midi_key(key: i32) -> Option<u8> {
    (0..=MAX_KEY).contains(&key).then_some(key as u8)
}
