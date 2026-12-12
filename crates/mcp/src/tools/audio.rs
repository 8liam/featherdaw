//! Offline audio file editing.

use serde_json::json;
use studio_control::{AudioEditSpec, RequestPayload, Response, SessionCommand};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::error::ToolError;

fn edit_audio_file(studio: &mut Studio, args: AudioEditSpec) -> ToolResult {
    let payload = RequestPayload::Session(SessionCommand::EditAudioFile(args));
    match studio.request(payload)? {
        Response::AudioFileEdited {
            path,
            frames,
            sample_rate,
            channels,
            peak,
            clip,
            channel,
            length,
        } => Ok(json!({
            "path": path,
            "frames": frames,
            "sample_rate": sample_rate,
            "channels": channels,
            "duration_secs": frames as f64 / f64::from(sample_rate.max(1)),
            "peak": peak,
            "silent": peak <= 0.0,
            "clip": clip.map(|id| id.0),
            "channel": channel.map(|id| id.0),
            "length": length.map(|ticks| ticks.0),
        })),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// Registers the audio editing tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<AudioEditSpec, _>(
        "edit_audio_file",
        "Edit an audio file like the app's audio editor and write the result to a new 32-bit \
         float WAV at the source's sample rate. ops run in order on frame ranges \
         ({\"start\", \"end\"}, end exclusive, at the file's own rate, against the audio as \
         earlier ops left it): cut, copy, paste (at), delete, trim (keep only the range), \
         silence, normalize (peak_db, default 0), reverse, fade_in, fade_out, gain (db) and \
         insert_silence (at, frames). Omitted ranges on silence, normalize, reverse and gain \
         cover the whole file. cut and copy feed later pastes in the same call. The source \
         must be in a library folder; output must be a .wav in an existing folder and is \
         never the source unless overwrite is true. Nothing is written when an op fails. \
         place {track, start, mixer_track} also puts the new file in the playlist as an \
         audio clip (one undo step), like the editor's Send to playlist.",
        Effect::Edit,
        edit_audio_file,
    );
}
