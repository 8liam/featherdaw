//! Conversion into `studio_core` pattern types.

use studio_core::ids::{ChannelId, NoteId};
use studio_core::project::{Glide as CoreGlide, Note, NoteExpression, PatternLane};

use super::types::{ComposedNote, Glide};

/// Orders notes by start, then key, as pattern lanes require.
pub fn sort_notes(notes: &mut [ComposedNote]) {
    notes.sort_by_key(|note| (note.start, note.key));
}

/// A sorted pattern lane. `next_id` supplies ids, usually from the project.
pub fn into_lane(
    notes: &[ComposedNote],
    channel: ChannelId,
    mut next_id: impl FnMut() -> NoteId,
) -> PatternLane {
    let mut sorted = notes.to_vec();
    sort_notes(&mut sorted);
    PatternLane {
        channel,
        notes: sorted
            .into_iter()
            .map(|note| Note {
                id: next_id(),
                start: note.start,
                length: note.length,
                key: note.key,
                velocity: note.velocity,
                pan: 0.0,
                muted: false,
                expr: NoteExpression {
                    glide: match note.glide {
                        Glide::Off => CoreGlide::Off,
                        Glide::Slide => CoreGlide::Slide,
                        Glide::Portamento => CoreGlide::Portamento,
                    },
                    ..NoteExpression::default()
                },
            })
            .collect(),
    }
}
