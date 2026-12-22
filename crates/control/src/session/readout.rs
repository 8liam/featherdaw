//! Visualizer readouts, for the app's live handler.

use studio_core::EffectSlotId;
use studio_plugin::Readout;
use studio_plugin::visual::{
    MeterReading, SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ, SpectrumAnalyzer, VisualTap,
};

use super::config::{DEFAULT_READOUT_BANDS, MAX_READOUT_BANDS};
use crate::error::{ControlError, Invalid};
use crate::view::{GainMeterView, Response, SpectrumBandView};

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

/// What an effect's meters show now, levels in dBFS, with the gain meters
/// its own `readout` names.
pub fn effect_meters_readout(
    slot: EffectSlotId,
    reading: MeterReading,
    readout: Option<Readout>,
) -> Response {
    let gains = match readout {
        Some(Readout::Gain(gain)) => gain
            .meters
            .into_iter()
            .flatten()
            .map(|meter| GainMeterView {
                label: meter.label.to_owned(),
                db: meter.db,
            })
            .collect(),
        _ => Vec::new(),
    };
    Response::EffectMeters {
        slot,
        input_db: reading.input.map(amplitude_db),
        output_db: reading.output.map(amplitude_db),
        reduction_db: reading.reduction_db.max(0.0),
        correlation: reading.correlation,
        width: reading.width,
        gains,
    }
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

    #[test]
    #[allow(clippy::panic, reason = "test")]
    fn meters_read_back_in_decibels() {
        let reading = MeterReading {
            input: [0.5, 0.0],
            output: [1.0, 0.25],
            reduction_db: 3.0,
            correlation: 0.5,
            width: 0.2,
        };
        let mut meters = [None; studio_plugin::config::MAX_GAIN_METERS];
        meters[0] = Some(studio_plugin::GainMeter {
            label: "Clip",
            db: -3.0,
        });
        let readout = Readout::Gain(studio_plugin::GainReadout {
            cycle: None,
            meters,
        });
        let Response::EffectMeters {
            input_db,
            output_db,
            reduction_db,
            gains,
            ..
        } = effect_meters_readout(EffectSlotId(4), reading, Some(readout))
        else {
            panic!("not meters");
        };
        assert!((input_db[0] + 6.02).abs() < 0.05, "{input_db:?}");
        assert_eq!(input_db[1], studio_plugin::visual::SILENCE_DB);
        assert!(output_db[0].abs() < 0.01, "{output_db:?}");
        assert_eq!(reduction_db, 3.0);
        let clip = GainMeterView {
            label: "Clip".to_owned(),
            db: -3.0,
        };
        assert_eq!(gains, [clip]);
    }
}
