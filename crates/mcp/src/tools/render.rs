//! Rendering the song to WAV and measuring the result.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_control::{BitDepthSpec, RequestPayload, Response, SessionCommand};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::error::ToolError;

/// Arguments of `render_wav`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderArgs {
    /// Absolute .wav path in an existing folder. Overwrites an existing file.
    pub path: PathBuf,
    /// Frames per second; defaults to 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// pcm16 (default) or pcm24.
    #[serde(default)]
    pub bit_depth: Option<BitDepthSpec>,
}

fn render(studio: &mut Studio, args: RenderArgs) -> ToolResult {
    let payload = RequestPayload::Session(SessionCommand::Render {
        path: args.path,
        sample_rate: args.sample_rate,
        bit_depth: args.bit_depth,
    });
    let report = match studio.request(payload)? {
        Response::Rendered(report) => report,
        other => return Err(ToolError::Unexpected(format!("{other:?}"))),
    };
    let measured = match studio_analysis::analyze_file(&report.path) {
        Ok(analysis) => json!({
            "peak_dbfs": analysis.peak_dbfs,
            "rms_dbfs": analysis.rms_dbfs,
            "loudness_lufs": analysis.loudness_lufs,
            "tempo_bpm": analysis.tempo.map(|tempo| tempo.bpm),
            "key": analysis.key.map(|key| key.to_string()),
        }),
        Err(error) => json!({"error": error.to_string()}),
    };
    Ok(json!({
        "path": report.path,
        "duration_secs": report.seconds,
        "sample_rate": report.sample_rate,
        "frames": report.frames,
        "peak": report.peak,
        "silent": report.peak <= 0.0,
        "skipped_samples": report.skipped_samples,
        "measured": measured,
    }))
}

/// Registers the render tool.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<RenderArgs, _>(
        "render_wav",
        "Render the song (the playlist) to a WAV file and measure it: duration, sample peak, \
         RMS and approximate integrated loudness. Place clips first; an empty playlist renders \
         silence. Headless renders include hosted plugins that list_processors shows.",
        Effect::Edit,
        render,
    );
}
