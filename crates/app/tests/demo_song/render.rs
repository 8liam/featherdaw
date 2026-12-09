//! Renders a project through the export path and measures the result.

use std::path::Path;
use std::sync::Arc;

use studio_core::{Project, SamplePool};
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_engine::{ExportOptions, export_wav};
use studio_media::decode_file;
use studio_plugin::{ProcessSetup, Registry};
use studio_project::compile_offline;

pub const RATE: u32 = 48_000;

/// Both channels of an exported WAV as floats.
pub struct Render {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

impl Render {
    pub fn seconds(&self) -> f64 {
        self.left.len() as f64 / f64::from(RATE)
    }

    pub fn peak(&self) -> f32 {
        self.left
            .iter()
            .chain(&self.right)
            .fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    /// Samples at full scale in either channel.
    pub fn clipped(&self) -> usize {
        self.left
            .iter()
            .chain(&self.right)
            .filter(|sample| sample.abs() >= 1.0)
            .count()
    }

    pub fn rms(&self) -> f32 {
        let frames = self.left.len().max(1) as f64;
        let sum: f64 = self
            .left
            .iter()
            .zip(&self.right)
            .map(|(l, r)| f64::from(*l).powi(2) + f64::from(*r).powi(2))
            .sum();
        (sum / (2.0 * frames)).sqrt() as f32
    }

    /// RMS of the frames in `start..end` seconds, in dBFS.
    pub fn db_between(&self, start: f64, end: f64) -> f32 {
        let from = ((start * f64::from(RATE)) as usize).min(self.left.len());
        let to = ((end * f64::from(RATE)) as usize).min(self.left.len());
        let slice = |channel: &[f32]| -> f64 {
            channel[from..to]
                .iter()
                .map(|s| f64::from(*s).powi(2))
                .sum()
        };
        let count = (to - from).max(1) as f64;
        let rms = ((slice(&self.left) + slice(&self.right)) / (2.0 * count)).sqrt();
        20.0 * (rms.max(1e-9) as f32).log10()
    }
}

/// Decodes every sample of the project at the export rate.
pub fn pool(project: &Project) -> SamplePool {
    let mut pool = SamplePool::new();
    for sample in &project.samples {
        let buffer = decode_file(&sample.path, RATE)
            .unwrap_or_else(|error| panic!("{}: {error}", sample.path.display()));
        pool.insert(sample.id, Arc::new(buffer));
    }
    pool
}

/// Exports like the app does and reads the file back.
pub fn render(project: &Project, path: &Path) -> Render {
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let registry = Arc::new(Registry::with_builtins());
    let (song, processors) = compile_offline(project, &pool(project), registry, setup);
    export_wav(&song, processors, RATE, &ExportOptions::default(), path).expect("export");
    let mut reader = hound::WavReader::open(path).expect("open");
    let samples: Vec<i32> = reader.samples().collect::<Result<_, _>>().expect("samples");
    let scale = f32::from(i16::MAX) + 1.0;
    let mut render = Render {
        left: Vec::new(),
        right: Vec::new(),
    };
    for [left, right] in samples.as_chunks::<2>().0 {
        render.left.push(*left as f32 / scale);
        render.right.push(*right as f32 / scale);
    }
    render
}
