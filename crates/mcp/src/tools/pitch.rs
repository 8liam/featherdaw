//! Note-by-note pitch editing.

use serde_json::{Value, json};
use studio_control::{
    PitchNoteView, PitchOpSpec, PitchSpec, RequestPayload, Response, SessionCommand,
};

use super::audio::renders_folder;
use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::error::ToolError;

fn note_json((index, note): (usize, PitchNoteView)) -> Value {
    json!({
        "note": index,
        "start": note.start,
        "end": note.end,
        "sung": note.sung,
        "pitch": note.pitch,
    })
}

fn edit_pitch(studio: &mut Studio, mut spec: PitchSpec) -> ToolResult {
    // An unsaved project has no Rendered folder.
    if spec.op == PitchOpSpec::Render
        && spec.dir.is_none()
        && studio.status()?.project_path.is_none()
    {
        spec.dir = Some(renders_folder()?);
    }
    let payload = RequestPayload::Session(SessionCommand::EditPitch { spec });
    match studio.request(payload)? {
        Response::Pitch {
            source,
            duration_secs,
            notes,
            path,
            peak,
            clip,
            channel,
            pattern,
            midi_notes,
        } => Ok(json!({
            "source": source,
            "duration_secs": duration_secs,
            "notes": notes.into_iter().enumerate().map(note_json).collect::<Vec<_>>(),
            "path": path,
            "peak": peak,
            "clip": clip.map(|id| id.0),
            "channel": channel.map(|id| id.0),
            "pattern": pattern.map(|id| id.0),
            "midi_notes": midi_notes,
        })),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// Registers the pitch editing tool.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<PitchSpec, _>(
        "edit_pitch",
        "Pitch-edit one voice note by note (vocals, chops), formants kept. detect lists the \
         sung notes with index, seconds and pitch in MIDI keys. render applies edits and writes \
         \"<name> tuned.wav\"; with clip, the clip then plays it (one undo step). to_midi writes \
         the notes to a new pattern, lined up with the clip's start, to double a vocal. A \
         clip render saves its edits; later calls on the clip add to them. For a quick tune set root, scale and \
         correction 1. Works on one voice, not chords or full mixes.",
        Effect::Edit,
        edit_pitch,
    );
}
