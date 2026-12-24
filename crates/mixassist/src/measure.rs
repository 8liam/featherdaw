//! Offline renders and their levels.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use studio_analysis::features::integrated_loudness_channels;
use studio_control::{BitDepthSpec, RenderOptions, RenderSettings, isolate_track, render_wav};
use studio_core::{MixerTrackIndex, Project};
use studio_plugin::Registry;

use crate::config::{CLIP_LEVEL, DB_FLOOR, MEASURE_MASTER_GAIN};
use crate::error::MixError;
use crate::types::LevelView;

/// Linear gain to decibels, floored.
pub(crate) fn to_db(linear: f32) -> f32 {
    if linear <= 0.0 {
        return DB_FLOOR;
    }
    (20.0 * linear.log10()).max(DB_FLOOR)
}

/// Decibels to linear gain.
pub(crate) fn from_db(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// A rendered file read back.
pub(crate) struct Rendered {
    /// Peak before the WAV writer clamps, linear.
    pub(crate) peak: f32,
    /// Samples per output channel.
    pub(crate) channels: Vec<Vec<f32>>,
    /// Frames per second.
    pub(crate) sample_rate: u32,
    /// Length in seconds.
    pub(crate) seconds: f64,
}

impl Rendered {
    /// Channels averaged to mono.
    pub(crate) fn mono(&self) -> Vec<f32> {
        let count = self.channels.len().max(1) as f32;
        let frames = self.channels.first().map_or(0, Vec::len);
        (0..frames)
            .map(|frame| {
                self.channels
                    .iter()
                    .filter_map(|channel| channel.get(frame))
                    .sum::<f32>()
                    / count
            })
            .collect()
    }

    /// Integrated loudness over every channel, as BS.1770 sums channel power.
    pub(crate) fn loudness(&self) -> Option<f32> {
        let channels: Vec<&[f32]> = self.channels.iter().map(Vec::as_slice).collect();
        integrated_loudness_channels(&channels, self.sample_rate)
    }

    /// Level, with `gain_db` added back.
    pub(crate) fn level(&self, gain_db: f32) -> LevelView {
        let peak = self.peak * from_db(gain_db);
        LevelView {
            peak_dbfs: to_db(peak),
            loudness_lufs: self.loudness().map(|lufs| lufs + gain_db),
            clipping: peak > CLIP_LEVEL,
        }
    }
}

/// Renders `project` to `path` at 24 bits and reads it back.
pub(crate) fn render(
    project: &Project,
    registry: &Arc<Registry>,
    path: PathBuf,
    sample_rate: u32,
) -> Result<Rendered, MixError> {
    let settings = RenderSettings {
        path,
        options: RenderOptions {
            bit_depth: BitDepthSpec::Pcm24,
            ..RenderOptions::new(sample_rate)
        },
    };
    let report = render_wav(project, Arc::clone(registry), &settings)?;
    let channels = read_wav(&settings.path)?;
    Ok(Rendered {
        peak: report.peak,
        channels,
        sample_rate,
        seconds: report.seconds,
    })
}

/// Reads a WAV file into one sample vector per channel.
pub(crate) fn read_wav(path: &Path) -> Result<Vec<Vec<f32>>, MixError> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let count = usize::from(spec.channels.max(1));
    let full_scale = (1_i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
    let mut channels = vec![Vec::new(); count];
    match spec.sample_format {
        hound::SampleFormat::Int => {
            for (index, sample) in reader.samples::<i32>().enumerate() {
                channels[index % count].push(sample? as f32 / full_scale);
            }
        }
        hound::SampleFormat::Float => {
            for (index, sample) in reader.samples::<f32>().enumerate() {
                channels[index % count].push(sample?);
            }
        }
    }
    Ok(channels)
}

/// What a measurement render hears.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Listen {
    /// The whole mix.
    Mix,
    /// One insert soloed.
    Solo(MixerTrackIndex),
}

/// A copy of `project` set up to measure the master input: master effects
/// off and the master fader at `MEASURE_MASTER_GAIN`, so nothing clamps.
/// Returns the gain in dB to add back to measured levels.
pub(crate) fn measurement_copy(project: &Project, listen: Listen) -> (Project, f32) {
    let mut copy = match listen {
        Listen::Solo(track) => isolate_track(project, track),
        Listen::Mix => {
            let mut copy = project.clone();
            for track in &mut copy.mixer.tracks {
                track.solo = false;
            }
            copy
        }
    };
    let master = usize::from(MixerTrackIndex::MASTER.0);
    if let Some(master) = copy.mixer.tracks.get_mut(master) {
        master.volume = MEASURE_MASTER_GAIN;
        for slot in &mut master.effects {
            slot.enabled = false;
        }
    }
    (copy, -to_db(MEASURE_MASTER_GAIN))
}

/// Renders the master input of `project` as `listen` hears it.
pub(crate) fn measure(
    project: &Project,
    registry: &Arc<Registry>,
    dir: &Path,
    name: &str,
    sample_rate: u32,
    listen: Listen,
) -> Result<(Rendered, LevelView), MixError> {
    let (copy, gain_db) = measurement_copy(project, listen);
    let rendered = render(
        &copy,
        registry,
        dir.join(format!("{name}.wav")),
        sample_rate,
    )?;
    let level = rendered.level(gain_db);
    Ok((rendered, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decibels_round_trip() {
        assert!((to_db(from_db(-6.0)) + 6.0).abs() < 1e-4);
        assert_eq!(to_db(0.0), DB_FLOOR);
    }
}
