//! Renders a project to WAV the way the app's export does.

use std::sync::Arc;

use studio_core::{Project, SamplePool};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, export_wav};
use studio_plugin::{ProcessSetup, Registry};
use studio_project::compile_offline_hosted;

use super::types::RenderSettings;
use crate::error::{ControlError, Invalid};
use crate::view::RenderReport;

/// Decodes every sample, compiles the song and writes the WAV. Samples that
/// cannot be decoded play silent and are listed in the report. Blocking.
pub fn render_wav(
    project: &Project,
    registry: Arc<Registry>,
    settings: &RenderSettings,
) -> Result<RenderReport, ControlError> {
    if settings.sample_rate == 0 {
        return Err(Invalid::SampleRate.into());
    }
    let mut pool = SamplePool::new();
    let mut skipped_samples = Vec::new();
    for sample in &project.samples {
        match studio_media::decode_file(&sample.path, settings.sample_rate) {
            Ok(buffer) => {
                pool.insert(sample.id, Arc::new(buffer));
            }
            Err(error) => {
                tracing::warn!(%error, path = %sample.path.display(), "sample skipped in render");
                skipped_samples.push(sample.path.clone());
            }
        }
    }
    let setup = ProcessSetup {
        sample_rate: settings.sample_rate,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    // The host keeps hosted plugins' controllers alive until the render
    // ends, so they shut down on this thread after their processors.
    let (song, processors, host) = compile_offline_hosted(project, &pool, registry, setup);
    let options = ExportOptions {
        bit_depth: settings.bit_depth.into(),
    };
    let report = export_wav(
        &song,
        processors,
        settings.sample_rate,
        &options,
        &settings.path,
    )?;
    drop(host);
    Ok(RenderReport {
        path: settings.path.clone(),
        sample_rate: settings.sample_rate,
        frames: report.frames,
        seconds: report.frames as f64 / f64::from(settings.sample_rate),
        peak: report.peak,
        skipped_samples,
    })
}
