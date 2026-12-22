//! Fitting an audio clip to the song tempo, with the loop's own tempo
//! detected when it is not given.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_analysis::config::NATIVE_SAMPLE_RATE;
use studio_control::{ClipStretchSpec, Command, RequestPayload, Response};
use studio_core::time::ticks_per_bar;
use studio_core::{ChannelKind, ClipId, ClipSource, PPQ, Project};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::error::ToolError;

/// Arguments of `fit_audio_clip_to_tempo`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FitArgs {
    /// Audio clip id.
    pub clip: u64,
    /// Tempo the loop was recorded at. Omitted, it is detected from the
    /// audio and rounded so the loop lasts whole bars.
    #[serde(default)]
    pub source_bpm: Option<f64>,
    /// Scale the clip length with the stretch so the same audio stays in
    /// the clip. Defaults to true.
    #[serde(default)]
    pub resize: Option<bool>,
}

/// The sample file the audio clip `id` plays.
fn clip_file(project: &Project, id: ClipId) -> Result<std::path::PathBuf, ToolError> {
    let clip = project
        .clip(id)
        .ok_or_else(|| ToolError::Arguments(format!("clip {} not found", id.0)))?;
    let ClipSource::Audio { channel, .. } = clip.source else {
        return Err(ToolError::Arguments(format!(
            "clip {} is not an audio clip",
            id.0
        )));
    };
    project
        .channel(channel)
        .and_then(|channel| match channel.kind {
            ChannelKind::AudioClip { sample } => project.sample(sample),
            _ => None,
        })
        .map(|sample| sample.path.clone())
        .ok_or_else(|| ToolError::Arguments(format!("clip {} has no sample file", id.0)))
}

/// The tempo the audio clip `id` was recorded at, detected from its file.
fn detect(studio: &mut Studio, id: ClipId) -> Result<f64, ToolError> {
    let project = studio.project_copy()?;
    let path = clip_file(&project, id)?;
    let buffer = studio_media::decode_file(&path, NATIVE_SAMPLE_RATE)
        .map_err(|error| ToolError::Unexpected(format!("{}: {error}", path.display())))?;
    let beats_per_bar = ticks_per_bar(project.time_signature).0 as f64 / f64::from(PPQ);
    studio_analysis::loop_tempo(&buffer, beats_per_bar, project.tempo.0 as f32).ok_or_else(|| {
        ToolError::Arguments(format!(
            "no steady beat found in {}; pass source_bpm",
            path.display()
        ))
    })
}

fn fit(studio: &mut Studio, args: FitArgs) -> ToolResult {
    let clip = ClipId(args.clip);
    let (source_bpm, detected) = match args.source_bpm {
        Some(bpm) => (bpm, false),
        None => (detect(studio, clip)?, true),
    };
    let command = Command::SetAudioClipStretch {
        clip,
        stretch: Some(ClipStretchSpec::Tempo { source_bpm }),
        semitones: None,
        cents: None,
        resize: args.resize,
        reverse: None,
        varispeed: None,
        stretch_mode: None,
        source_bpm: None,
        follow_tempo: None,
    };
    match studio.request(RequestPayload::Command(command))? {
        Response::AudioClipSet { clip } => Ok(json!({
            "source_bpm": source_bpm,
            "detected": detected,
            "clip": clip,
        })),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// Registers `fit_audio_clip_to_tempo`.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<FitArgs, _>(
        "fit_audio_clip_to_tempo",
        "Stretch an audio clip so a loop recorded at source_bpm follows the song tempo. \
         Without source_bpm its tempo is detected from the file, in whole bars. Returns \
         source_bpm, detected and the clip.",
        Effect::Edit,
        fit,
    );
}
