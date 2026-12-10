//! Per-class mixing rules and masking hints.

use studio_analysis::{SampleClass, SpectralFeatures};

use crate::config::{MASKING_BAND_SHARE, low_cut};
use crate::types::{Band, MaskingHint, SoundClass};

/// The crate's class for an analysis class.
pub(super) fn sound_class(class: SampleClass) -> SoundClass {
    match class {
        SampleClass::Kick => SoundClass::Kick,
        SampleClass::Snare => SoundClass::Snare,
        SampleClass::Clap => SoundClass::Clap,
        SampleClass::Hat => SoundClass::Hat,
        SampleClass::Cymbal => SoundClass::Cymbal,
        SampleClass::Perc => SoundClass::Perc,
        SampleClass::Bass => SoundClass::Bass,
        SampleClass::Tonal => SoundClass::Tonal,
        SampleClass::Vocal => SoundClass::Vocal,
        SampleClass::Fx => SoundClass::Fx,
        SampleClass::Loop => SoundClass::Loop,
    }
}

/// Whether a class is panned off center. Kick, bass, snare, clap, vocal and
/// loops stay in the middle.
pub(super) fn spread(class: SoundClass) -> bool {
    matches!(
        class,
        SoundClass::Hat
            | SoundClass::Cymbal
            | SoundClass::Perc
            | SoundClass::Tonal
            | SoundClass::Fx
    )
}

/// Low cut frequency for a class, or `None` to keep its lows.
pub(super) fn low_cut_hz(class: SoundClass) -> Option<f64> {
    match class {
        SoundClass::Hat => Some(low_cut::HAT_HZ),
        SoundClass::Cymbal => Some(low_cut::CYMBAL_HZ),
        SoundClass::Perc => Some(low_cut::PERC_HZ),
        SoundClass::Snare => Some(low_cut::SNARE_HZ),
        SoundClass::Clap => Some(low_cut::CLAP_HZ),
        SoundClass::Tonal => Some(low_cut::TONAL_HZ),
        SoundClass::Vocal => Some(low_cut::VOCAL_HZ),
        SoundClass::Fx => Some(low_cut::FX_HZ),
        SoundClass::Kick | SoundClass::Bass | SoundClass::Loop | SoundClass::Silent => None,
    }
}

/// Whether a class gets gentle drum compression.
pub(super) fn compress(class: SoundClass) -> bool {
    matches!(
        class,
        SoundClass::Kick | SoundClass::Snare | SoundClass::Clap | SoundClass::Loop
    )
}

fn band_text(band: Band) -> &'static str {
    match band {
        Band::Low => "below 150 Hz",
        Band::Body => "between 150 and 500 Hz",
        Band::High => "above 5 kHz",
    }
}

/// Pairs of tracks with most of their energy in the same band.
pub(super) fn masking_hints(tracks: &[(u16, &str, &SpectralFeatures)]) -> Vec<MaskingHint> {
    let bands = |features: &SpectralFeatures| {
        [
            (Band::Low, features.low_band_ratio),
            (Band::Body, features.body_band_ratio),
            (Band::High, features.high_band_ratio),
        ]
    };
    let mut hints = Vec::new();
    for (position, (a, a_name, a_features)) in tracks.iter().enumerate() {
        for (b, b_name, b_features) in &tracks[position + 1..] {
            for ((band, a_share), (_, b_share)) in
                bands(a_features).into_iter().zip(bands(b_features))
            {
                if a_share > MASKING_BAND_SHARE && b_share > MASKING_BAND_SHARE {
                    hints.push(MaskingHint {
                        band,
                        tracks: [*a, *b],
                        message: format!(
                            "{a_name} and {b_name} both carry most of their energy {}; cut or duck one of them there.",
                            band_text(band)
                        ),
                    });
                }
            }
        }
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features(low: f32, body: f32, high: f32) -> SpectralFeatures {
        SpectralFeatures {
            centroid_hz: 0.0,
            rolloff_hz: 0.0,
            low_band_ratio: low,
            body_band_ratio: body,
            high_band_ratio: high,
            flatness: 0.0,
            decay_secs: 0.0,
            tail_ratio: 0.0,
            chroma_peakiness: 1.0,
        }
    }

    #[test]
    fn two_low_heavy_tracks_mask() {
        let kick = features(0.8, 0.1, 0.0);
        let bass = features(0.7, 0.2, 0.0);
        let hat = features(0.0, 0.0, 0.9);
        let hints = masking_hints(&[(1, "Kick", &kick), (2, "Bass", &bass), (3, "Hat", &hat)]);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].band, Band::Low);
        assert_eq!(hints[0].tracks, [1, 2]);
    }

    #[test]
    fn lows_stay_on_kick_and_bass() {
        assert_eq!(low_cut_hz(SoundClass::Kick), None);
        assert_eq!(low_cut_hz(SoundClass::Bass), None);
        assert_eq!(low_cut_hz(SoundClass::Hat), Some(low_cut::HAT_HZ));
        assert!(!spread(SoundClass::Kick));
        assert!(spread(SoundClass::Hat));
    }
}
