//! Offline audio file editing.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_control::{
    AudioEditOpSpec, AudioEditSpec, AudioPlaceSpec, RequestPayload, Response, SessionCommand,
};
use studio_library::LibraryError;

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{EDIT_MAX_FILES, EDIT_SUFFIX, RENDER_EXTENSION, RENDERS_DIR};
use crate::error::ToolError;

/// Arguments of `edit_audio_file`: the wire spec with an optional output.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditAudioArgs {
    /// Absolute path of the audio file to read, inside a library folder.
    pub source: PathBuf,
    /// Absolute path of the .wav file to write. Omitted, the file goes to
    /// the server's Renders library folder as "<source name> edit.wav".
    #[serde(default)]
    pub output: Option<PathBuf>,
    /// Edits applied in order; cut and copy feed later pastes.
    pub ops: Vec<AudioEditOpSpec>,
    /// Allow `output` to be the source file. Off by default, so the source
    /// is never replaced by accident.
    #[serde(default)]
    pub overwrite: bool,
    /// Place the written file in the playlist as an audio clip, in the same
    /// request and one undo step.
    #[serde(default)]
    pub place: Option<AudioPlaceSpec>,
}

/// The Renders folder in the cache directory, created and registered as a
/// library folder, so samplers and searches accept files written there.
pub(super) fn renders_folder() -> Result<PathBuf, ToolError> {
    let dir = studio_utils::paths::cache_dir()
        .map_err(LibraryError::from)?
        .join(RENDERS_DIR);
    std::fs::create_dir_all(&dir)?;
    let mut config = studio_library::load_config()?;
    match config.add_folder(&dir) {
        Ok(_) => studio_library::save_config(&config)?,
        Err(LibraryError::AlreadyInLibrary(_)) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(dir)
}

/// "<stem> edit.wav" in `dir`, or "<stem> edit N.wav" when that is taken.
fn free_name(dir: &Path, source: &Path) -> Result<PathBuf, ToolError> {
    let stem = source
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    (1..=EDIT_MAX_FILES)
        .map(|number| match number {
            1 => format!("{stem}{EDIT_SUFFIX}.{RENDER_EXTENSION}"),
            _ => format!("{stem}{EDIT_SUFFIX} {number}.{RENDER_EXTENSION}"),
        })
        .map(|name| dir.join(name))
        .find(|path| !path.exists())
        .ok_or_else(|| ToolError::Unexpected(format!("no free file name in {}", dir.display())))
}

fn edit_audio_file(studio: &mut Studio, args: EditAudioArgs) -> ToolResult {
    let output = match args.output {
        Some(output) => output,
        None => free_name(&renders_folder()?, &args.source)?,
    };
    let spec = AudioEditSpec {
        source: args.source,
        output,
        ops: args.ops,
        overwrite: args.overwrite,
        place: args.place,
    };
    let payload = RequestPayload::Session(SessionCommand::EditAudioFile(spec));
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
    registry.add::<EditAudioArgs, _>(
        "edit_audio_file",
        "Edit an audio file like the app's audio editor and write the result to a new 32-bit \
         float WAV at the source's sample rate. ops run in order on frame ranges \
         ({\"start\", \"end\"}, end exclusive, at the file's own rate, against the audio as \
         earlier ops left it): cut, copy, paste (at), delete, trim (keep only the range), \
         silence, normalize (peak_db, default 0), reverse, fade_in, fade_out, gain (db), \
         isolate (part: harmonic, percussive, mid or side) and insert_silence (at, frames). \
         Omitted ranges on silence, normalize, reverse, gain and isolate cover the whole file. cut and copy feed later pastes in the same call. The source \
         must be in a library folder; output must be a .wav in an existing folder and is \
         never the source unless overwrite is true. Without output the file goes to a Renders \
         folder in the server's cache directory, registered as a library folder, so \
         add_sampler_channel and the samplers can load it without touching the user's kits. Nothing is written when an op fails. \
         place {track, start, mixer_track} also puts the new file in the playlist as an \
         audio clip (one undo step), like the editor's Send to playlist.",
        Effect::Edit,
        edit_audio_file,
    );
}
