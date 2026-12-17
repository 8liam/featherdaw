//! Visualizer readouts, for the app's live handler.

use studio_core::EffectSlotId;
use studio_plugin::visual::{SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ, SpectrumAnalyzer, VisualTap};

use super::config::{DEFAULT_READOUT_BANDS, MAX_READOUT_BANDS};
use crate::error::{ControlError, Invalid};
use crate::view::{Response, SpectrumBandView};

/// A linear amplitude in dBFS, floored at the visualizer's silence level.
pub fn amplitude_db(amplitude: f32) -> f32 {
    if amplitude > 0.0 {
        (20.0 * amplitude.log10()).max(studio_plugin::visual::SILENCE_DB)
    } else {
        studio_plugin::visual::SILENCE_DB
    }
}

/// What `tap` shows now: levels and `bands` spectrum bands (default 16).
pub fn visualizer_readout(
    slot: EffectSlotId,
    tap: &VisualTap,
    bands: Option<usize>,
) -> Result<Response, ControlError> {
    let count = bands.unwrap_or(DEFAULT_READOUT_BANDS);
    if count == 0 || count > MAX_READOUT_BANDS {
        return Err(Invalid::ReadoutBands(count).into());
    }
    let rate = tap.sample_rate();
    let mut analyzer = SpectrumAnalyzer::default();
    let (mut left, mut right) = (Vec::new(), Vec::new());
    tap.snapshot(analyzer.size(), &mut left, &mut right);
    let mono: Vec<f32> = left
        .iter()
        .zip(&right)
        .map(|(l, r)| 0.5 * (l + r))
        .collect();
    let mut levels = Vec::new();
    analyzer.analyze(&mono, rate.max(1), count, &mut levels);
    let top = SPECTRUM_MAX_HZ.min(f64::from(rate.max(1)) / 2.0);
    let ratio = (top / SPECTRUM_MIN_HZ).max(1.0);
    let bands = levels
        .iter()
        .enumerate()
        .map(|(index, level)| SpectrumBandView {
            hz: (SPECTRUM_MIN_HZ * ratio.powf((index as f64 + 0.5) / count as f64)) as f32,
            db: *level,
        })
        .collect();
    let now = tap.levels();
    Ok(Response::VisualizerReadout {
        slot,
        sample_rate: rate,
        peak_db: now.peak.map(amplitude_db),
        rms_db: now.rms.map(amplitude_db),
        bands,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::panic, reason = "test")]
    fn a_sine_reads_back_in_its_band() {
        let tap = VisualTap::default();
        tap.set_sample_rate(48_000);
        let sine: Vec<f32> = (0..8192)
            .map(|i| 0.5 * (std::f32::consts::TAU * 1000.0 * i as f32 / 48_000.0).sin())
            .collect();
        tap.write(&sine, &sine);
        tap.set_levels(studio_plugin::visual::Levels {
            peak: [0.5, 0.5],
            rms: [0.35, 0.35],
        });
        let Response::VisualizerReadout { peak_db, bands, .. } =
            visualizer_readout(EffectSlotId(3), &tap, Some(10)).unwrap()
        else {
            panic!("not a readout");
        };
        assert!((peak_db[0] + 6.02).abs() < 0.05, "{peak_db:?}");
        let loudest = bands.iter().max_by(|a, b| a.db.total_cmp(&b.db)).unwrap();
        assert!(loudest.hz > 600.0 && loudest.hz < 1700.0, "{bands:?}");
        assert!(visualizer_readout(EffectSlotId(3), &tap, Some(0)).is_err());
    }
}
