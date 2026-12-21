//! Rendering the song to an audio file and measuring it, rendering stems,
//! consolidating clips and bouncing patterns to audio.

use serde_json::{Value, json};
use studio_control::{
    BouncePatternSpec, ConsolidateSpec, LoudnessReport, Query, RenderSpec, RequestPayload,
    Response, SessionCommand, StemSpec,
};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::error::ToolError;

/// Levels of a rendered file, or why they could not be read. `tempo_bpm` is
/// the project's tempo; what the audio suggests is labelled an estimate,
/// with its tempo folded toward the project's to undo half or double time.
fn measure(path: &std::path::Path, project_bpm: f64) -> Value {
    match studio_analysis::analyze_file(path) {
        Ok(analysis) => json!({
            "peak_dbfs": analysis.peak_dbfs,
            "rms_dbfs": analysis.rms_dbfs,
            "loudness_lufs": analysis.loudness_lufs,
            "tempo_bpm": project_bpm,
            "tempo_estimate_bpm": analysis
                .tempo
                .map(|tempo| tempo.folded_toward(project_bpm as f32).bpm),
            "key_estimate": analysis.key.map(|key| key.to_string()),
            "key_estimate_relative": analysis.key.map(|key| key.relative().to_string()),
            "key_confidence": analysis.key.map(|key| key.confidence),
        }),
        Err(error) => json!({"error": error.to_string()}),
    }
}

/// The export's own BS.1770 reading: integrated loudness and true peak
/// after the level gain, and the gain itself.
fn loudness(report: &LoudnessReport) -> Value {
    json!({
        "integrated_lufs": report.integrated_lufs,
        "true_peak_dbtp": report.true_peak_dbtp,
        "gain_db": report.gain_db,
    })
}

fn project_bpm(studio: &mut Studio) -> Result<f64, ToolError> {
    match studio.request(RequestPayload::Query(Query::Info))? {
        Response::Info(info) => Ok(info.tempo_bpm),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

fn render(studio: &mut Studio, args: RenderSpec) -> ToolResult {
    let bpm = project_bpm(studio)?;
    let report = match studio.request(RequestPayload::Session(SessionCommand::Render(args)))? {
        Response::Rendered(report) => report,
        other => return Err(ToolError::Unexpected(format!("{other:?}"))),
    };
    Ok(json!({
        "path": report.path,
        "duration_secs": report.seconds,
        "sample_rate": report.sample_rate,
        "frames": report.frames,
        "peak": report.peak,
        "silent": report.peak <= 0.0,
        "skipped_samples": report.skipped_samples,
        "loudness": loudness(&report.loudness),
        "measured": measure(&report.path, bpm),
    }))
}

fn render_stems(studio: &mut Studio, args: StemSpec) -> ToolResult {
    let payload = RequestPayload::Session(SessionCommand::RenderStems(args));
    let report = match studio.request(payload)? {
        Response::StemsRendered(report) => report,
        other => return Err(ToolError::Unexpected(format!("{other:?}"))),
    };
    let stems: Vec<Value> = report
        .stems
        .iter()
        .map(|stem| {
            json!({
                "track": stem.track.0,
                "name": stem.name,
                "path": stem.path,
                "duration_secs": stem.seconds,
                "frames": stem.frames,
                "peak": stem.peak,
                "silent": stem.peak <= 0.0,
                "loudness": loudness(&stem.loudness),
            })
        })
        .collect();
    Ok(json!({
        "sample_rate": report.sample_rate,
        "stems": stems,
        "skipped_samples": report.skipped_samples,
    }))
}

fn consolidate(studio: &mut Studio, args: ConsolidateSpec) -> ToolResult {
    placed(
        studio,
        RequestPayload::Session(SessionCommand::Consolidate(args)),
    )
}

fn bounce_pattern(studio: &mut Studio, args: BouncePatternSpec) -> ToolResult {
    placed(
        studio,
        RequestPayload::Session(SessionCommand::BouncePattern(args)),
    )
}

/// The audio clip a consolidate or pattern bounce placed.
fn placed(studio: &mut Studio, payload: RequestPayload) -> ToolResult {
    match studio.request(payload)? {
        Response::Consolidated {
            path,
            clip,
            channel,
            track,
            start,
            length,
            replaced,
        } => Ok(json!({
            "path": path,
            "clip": clip.0,
            "channel": channel.0,
            "track": track.0,
            "start": start.0,
            "length": length.0,
            "replaced": replaced.iter().map(|id| id.0).collect::<Vec<_>>(),
        })),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// Registers the render tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<RenderSpec, _>(
        "render_wav",
        "Render the song to an audio file and measure it: duration, peak, RMS and BS.1770 \
         loudness as render_report. measured.tempo_bpm is the project tempo; the tempo and key \
         estimates are guesses. level: normalize or a loudness target (gain only, capped by \
         true peak); loudness gives LUFS, dBTP and gain. An empty playlist renders silence. \
         Headless renders include hosted plugins.",
        Effect::Edit,
        render,
    );
    registry.add::<StemSpec, _>(
        "render_stems",
        "Render the master and one file per mixer track into an existing folder (FL's split \
         mixer tracks): \"<name> - Master.<ext>\" and \"<name> - NN <track>.<ext>\". Inserts \
         fed by channels and their route or send targets get a file; muted ones do not. Each is \
         soloed through the master, so with flat routing and no master effects they sum to the \
         master. Settings as render_wav; all take the master's level gain.",
        Effect::Edit,
        render_stems,
    );
    registry.add::<ConsolidateSpec, _>(
        "consolidate_clips",
        "Render pattern or audio clips to one WAV file (32-bit float) and replace them with an \
         audio clip at the earliest clip's start and track, as one undo step. Insert effects \
         are baked in; the master strip is left out because the new clip plays through it. \
         The file goes into dir, or a Rendered folder next to the saved project. undo restores \
         the clips.",
        Effect::Edit,
        consolidate,
    );
    registry.add::<BouncePatternSpec, _>(
        "bounce_pattern",
        "Render a pattern to a WAV file the way consolidate_clips does and place it as an audio \
         clip on track at start, as one undo step. The pattern and its clips stay.",
        Effect::Edit,
        bounce_pattern,
    );
}
