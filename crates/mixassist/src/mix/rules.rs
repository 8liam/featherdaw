//! Per-class mixing rules and masking hints.

use studio_analysis::{SampleClass, SpectralFeatures};
use studio_core::{AutomationTarget, ControllerKind, MixerTrackIndex, ProcessorKey, Project};
use studio_plugin::builtin::COMPRESSOR_ID;

use crate::config::genre_mode::CENTER_NAME_PREFIXES;
use crate::config::{BASS_NAME, BASS_NAME_PREFIXES, KICK_NAME_PREFIXES};
use crate::config::{MASKING_BAND_SHARE, low_cut};
use crate::types::{Band, MaskingHint, SoundClass};

/// The crate's class for an analysis class.
pub(super) fn sound_class(class: SampleClass) -> SoundClass {
    match class {
        SampleClass::Kick => SoundClass::Kick,
        SampleClass::Snare => SoundClass::Snare,
        SampleClass::Clap => SoundClass::Clap,
        SampleClass::Hat | SampleClass::OpenHat => SoundClass::Hat,
        SampleClass::Cymbal => SoundClass::Cymbal,
        SampleClass::Perc | SampleClass::Rim => SoundClass::Perc,
        SampleClass::Bass | SampleClass::Bass808 => SoundClass::Bass,
        SampleClass::Tonal => SoundClass::Tonal,
        SampleClass::Vocal | SampleClass::Chant => SoundClass::Vocal,
        SampleClass::Fx | SampleClass::Riser => SoundClass::Fx,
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

/// Whether a name marks a part rap mixes keep centered: a word of it starts
/// with kick, snare, clap, snap, 808, bass, vocal or vox.
pub(super) fn centered_by_name(name: &str) -> bool {
    named(name, &CENTER_NAME_PREFIXES)
}

/// Whether a word of `name` starts with one of `prefixes`.
fn named(name: &str, prefixes: &[&str]) -> bool {
    words(name).any(|word| prefixes.iter().any(|prefix| word.starts_with(prefix)))
}

fn words(name: &str) -> impl Iterator<Item = String> + '_ {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_lowercase)
}

/// Kick or bass, when a name says so. The sound alone is a poor judge here:
/// a distorted 808 reads as tonal and would lose its lows to a low cut.
pub fn low_end_by_name(name: &str) -> Option<SoundClass> {
    if named(name, &BASS_NAME_PREFIXES) || words(name).any(|word| word == BASS_NAME) {
        Some(SoundClass::Bass)
    } else if named(name, &KICK_NAME_PREFIXES) {
        Some(SoundClass::Kick)
    } else {
        None
    }
}

/// `target` and the inserts it routes through on the way to master.
fn path_to_master(project: &Project, target: MixerTrackIndex) -> Vec<MixerTrackIndex> {
    let mut path = vec![target];
    let mut at = target;
    while let Some(track) = project.mixer_track(at) {
        let next = track.route_to;
        if next == MixerTrackIndex::MASTER || path.contains(&next) {
            break;
        }
        path.push(next);
        at = next;
    }
    path
}

/// Whether `target` already ducks under `source`: `source` sidechains into a
/// compressor on `target`'s path, or a peak controller following `source`
/// turns something on that path down: a fader, a channel, or a parameter of
/// an instrument or effect there (an output gain, say).
pub(super) fn ducked(project: &Project, source: MixerTrackIndex, target: MixerTrackIndex) -> bool {
    let path = path_to_master(project, target);
    let compressed = |track: MixerTrackIndex| {
        project.mixer_track(track).is_some_and(|strip| {
            strip
                .effects
                .iter()
                .any(|slot| slot.enabled && slot.processor.processor.0 == COMPRESSOR_ID)
        })
    };
    let sidechained = project.mixer_track(source).is_some_and(|strip| {
        strip
            .sends
            .iter()
            .any(|send| send.sidechain && path.contains(&send.to) && compressed(send.to))
    });
    let on_path = |target: &AutomationTarget| match target {
        AutomationTarget::MixerTrack { track, .. } => path.contains(track),
        AutomationTarget::Channel { channel, .. } => project
            .channels
            .iter()
            .any(|c| c.id == *channel && path.contains(&c.mixer_track)),
        AutomationTarget::Processor {
            owner: ProcessorKey::Channel(channel) | ProcessorKey::ChannelNode { channel, .. },
            ..
        } => project
            .channels
            .iter()
            .any(|c| c.id == *channel && path.contains(&c.mixer_track)),
        // A send into the path feeds it, so turning that send down ducks.
        AutomationTarget::SendLevel { to, .. } => path.contains(to),
        AutomationTarget::Processor {
            owner: ProcessorKey::Effect(slot) | ProcessorKey::EffectNode { slot, .. },
            ..
        }
        | AutomationTarget::EffectSlot { slot, .. } => project
            .effect_position(*slot)
            .is_some_and(|(track, _)| path.contains(&track)),
        AutomationTarget::Tempo => false,
    };
    let peak_ducks = project.controllers.iter().any(|controller| {
        let ControllerKind::Peak(peak) = &controller.kind else {
            return false;
        };
        peak.source == source
            && controller
                .targets
                .iter()
                .any(|link| on_path(&link.target) && (peak.volume < 0.0 || link.max < link.min))
    });
    sidechained || peak_ducks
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
            peak_secs: 0.0,
            early_ratio: 0.0,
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
    fn rap_core_parts_are_found_by_name() {
        for name in [
            "Kick 1",
            "snare_02",
            "Snap",
            "808",
            "Lead Vox",
            "Vocals",
            "Clap Layer",
        ] {
            assert!(centered_by_name(name), "{name}");
        }
        for name in ["Hat", "Rim", "Bell Lead", "Pad", "Subtle FX"] {
            assert!(!centered_by_name(name), "{name}");
        }
    }

    #[test]
    fn names_tell_the_low_end() {
        for name in ["808", "Sub bass", "808 kick layer", "Reese"] {
            assert_eq!(low_end_by_name(name), Some(SoundClass::Bass), "{name}");
        }
        assert_eq!(low_end_by_name("Kick 2"), Some(SoundClass::Kick));
        for name in ["Lead", "Subtle pad", "Insert 4"] {
            assert_eq!(low_end_by_name(name), None, "{name}");
        }
    }

    /// A peak controller on the kick insert that turns down an effect
    /// parameter on the bass insert (Floorline's Output) is a duck.
    #[test]
    fn a_peak_controller_on_a_bass_effect_param_ducks() {
        use studio_core::{Controller, EffectSlot, PeakSettings, TargetLink};
        use studio_plugin::builtin::FLOORLINE_ID;
        use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

        let (kick, bass) = (MixerTrackIndex(1), MixerTrackIndex(2));
        let mut project = Project::new_default();
        let slot = project.allocate_effect_slot_id();
        let config = ProcessorConfig::new(ProcessorId::new(FLOORLINE_ID));
        project.mixer.tracks[usize::from(bass.0)]
            .effects
            .push(EffectSlot::new(slot, config));
        assert!(!ducked(&project, kick, bass));
        let id = project.allocate_controller_id();
        let mut controller = Controller::new(
            id,
            "Duck",
            ControllerKind::Peak(PeakSettings {
                base: 0.667,
                volume: -0.25,
                ..PeakSettings::new(kick)
            }),
        );
        controller
            .targets
            .push(TargetLink::full(AutomationTarget::Processor {
                owner: ProcessorKey::Effect(slot),
                param: ParamId(10),
            }));
        project.controllers.push(controller);
        assert!(ducked(&project, kick, bass));
        assert!(!ducked(&project, bass, kick));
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
