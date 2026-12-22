//! Pitch and level of parts of a sound.

use super::types::{Segment, SliceSpan};
use crate::features::{peak_dbfs, rms_dbfs, segment_pitch};

/// Measures each of `spans` in mono `samples`. A span past the end is cut
/// off there.
pub fn describe_segments(samples: &[f32], sample_rate: u32, spans: &[SliceSpan]) -> Vec<Segment> {
    spans
        .iter()
        .map(|span| {
            let end = (span.end as usize).min(samples.len());
            let part = &samples[(span.start as usize).min(end)..end];
            Segment {
                span: *span,
                rms_dbfs: rms_dbfs(part),
                peak_dbfs: peak_dbfs(part),
                pitch: segment_pitch(part, sample_rate),
            }
        })
        .collect()
}
