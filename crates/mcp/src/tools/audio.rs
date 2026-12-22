//! Offline audio file editing.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_control::{
    AudioEditOpSpec, AudioEditSpec, AudioPlaceSpec, ControlError, RequestPayload, Response,
    SampleTargetSpec, SessionCommand,
};
use studio_library::LibraryError;
use studio_media::edit::unused_output;

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::RENDERS_DIR;
use crate::error::ToolError;

/// Arguments of `edit_audio_file`: the wire spec with an optional output.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditAudioArgs {
    /// Absolute path of the audio file to read, inside a library folder.
    /// Omitted, the file `replace` plays now.
    #[serde(default)]
    pub source: Option<PathBuf>,
    /// Absolute path of the .wav file to write.
    #[serde(default)]
    pub output: Option<PathBuf>,
    /// Edits applied in order; cut and copy feed later pastes.
    pub ops: Vec<AudioEditOpSpec>,
    /// Allow `output` to be the source file.
    #[serde(default)]
    pub overwrite: bool,
    /// Move ranges and positions to zero crossings within 10 ms.
    #[serde(default)]
    pub snap: bool,
    /// Place the written file in the playlist as an audio clip.
    #[serde(default)]
    pub place: Option<AudioPlaceSpec>,
    /// Point this clip or channel at the written file.
    #[serde(default)]
    pub replace: Option<SampleTargetSpec>,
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

fn edit_audio_file(studio: &mut Studio, args: EditAudioArgs) -> ToolResult {
    let output = match (args.output, args.replace, &args.source) {
        (None, None, Some(source)) => {
            Some(unused_output(&renders_folder()?, source).map_err(ControlError::from)?)
        }
        (output, ..) => output,
    };
    let spec = AudioEditSpec {
        source: args.source,
        output,
        ops: args.ops,
        overwrite: args.overwrite,
        snap: args.snap,
        place: args.place,
        replace: args.replace,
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
         earlier ops left it). The source must be in a library folder; output must be a \
         .wav in an existing folder and is never the source unless overwrite is true. \
         Nothing is written when an op fails. \
         place {track, start, mixer_track} puts the new file in the playlist as an audio clip; \
         replace {clip} or {channel} points that clip or sampler at it instead (one undo step \
         either way) and can stand in for source. Without output a new \"<source> edit.wav\" goes to the Samples \
         folder beside the saved project with replace, else to a Renders library folder in \
         the server's cache directory.",
        Effect::Edit,
        edit_audio_file,
    );
}
