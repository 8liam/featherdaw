//! The factory presets. Each one lists parameters by name and gives the rest
//! their default, so a typo or an out-of-range value fails the build test
//! instead of loading as a silent clamp. `gen_presets` writes them to
//! `assets/presets`.

use crate::builtin::{ATLAS_ID, DESCANT_ID, TRISQUASH_ID};
use crate::builtin::{
    COMPRESSOR_ID, DELAY_ID, DISTORTION_ID, DRUMS_ID, EQ_ID, FM_ID, KICK_ID, REVERB_ID, SAMPLER_ID,
    SYNTH_ID, TRIOSC_ID,
};
use crate::builtin::{MAXIMIZER_ID, MULTIBAND_ID, SOFT_CLIPPER_ID, TRANSIENT_ID};
use crate::builtin::{PITCH_CORRECTOR_ID, PITCH_SHIFTER_ID, TIDELINE_ID};
use std::sync::OnceLock;

use crate::registry::Registry;
use crate::state::{ParamValue, ProcessorConfig, ProcessorId, ProcessorState, StateBlob};

use super::types::{Preset, PresetError};

/// One preset as authored: the parameters that differ from the default.
#[derive(Debug, Clone, Copy)]
pub struct FactoryPreset {
    /// Processor id.
    pub processor: &'static str,
    /// Folder under the presets root, such as `Instruments/Synth`.
    pub folder: &'static str,
    /// Preset name, also the file name.
    pub name: &'static str,
    /// Parameter name and plain value.
    pub values: &'static [(&'static str, f64)],
    /// Pack file for the Sampler, such as `Instruments/Synth/Lead - Soft [A3].wav`.
    pub sample: Option<&'static str>,
}

impl FactoryPreset {
    /// The file path under the presets root.
    pub fn relative_path(&self) -> String {
        format!("{}/{}.ospreset", self.folder, self.name)
    }

    /// Stable id: the folder and name, such as `Instruments/Synth/Warm Saw Pad`.
    pub fn id(&self) -> String {
        format!("{}/{}", self.folder, self.name)
    }

    /// Resolves names to ids and checks every value against its descriptor.
    /// Every parameter is written, so the preset does not depend on defaults.
    pub fn build(&self, registry: &Registry) -> Result<Preset, PresetError> {
        let id = ProcessorId::new(self.processor);
        let factory = registry
            .get(&id)
            .ok_or_else(|| PresetError::UnknownProcessor(self.processor.to_owned()))?;
        let blob = self.blob();
        let chain = super::weave::chain_for(self, registry)?.map(Box::new);
        let instance = factory
            .create(&ProcessorState {
                params: Vec::new(),
                blob: blob.clone(),
                chain: chain.clone(),
            })
            .map_err(|error| PresetError::InvalidState {
                processor: self.processor.to_owned(),
                reason: error.to_string(),
            })?;
        let descriptors = instance.controller.params();
        for (name, _) in self.values {
            if !descriptors.iter().any(|param| param.name == *name) {
                return Err(PresetError::UnknownParam {
                    processor: self.processor.to_owned(),
                    name: (*name).to_owned(),
                });
            }
        }
        let mut params = Vec::with_capacity(descriptors.len());
        for param in descriptors {
            let value = self
                .values
                .iter()
                .find(|(name, _)| param.name == *name)
                .map_or(param.default, |(_, value)| *value);
            if param.clamp(value) != value {
                return Err(PresetError::OutOfRange {
                    processor: self.processor.to_owned(),
                    name: param.name.to_string(),
                    value,
                });
            }
            params.push(ParamValue {
                id: param.id,
                value,
            });
        }
        Ok(Preset::new(
            self.name,
            ProcessorConfig {
                processor: id,
                state: ProcessorState {
                    params,
                    blob,
                    chain,
                },
                sandbox: None,
            },
        ))
    }
}

impl FactoryPreset {
    /// The saved non-parameter state: the Sampler's pack file, or the layer
    /// patches of an Atlas preset.
    fn blob(&self) -> StateBlob {
        if self.processor == ATLAS_ID {
            return super::atlas::layers_blob(self);
        }
        self.sample
            .map(|sample| StateBlob(format!("pack:/{sample}").into_bytes()))
            .unwrap_or_default()
    }
}

/// Every factory preset as authored, without building any. Cheap: it walks
/// static tables only.
pub fn factory_entries() -> impl Iterator<Item = &'static FactoryPreset> {
    TABLE
        .iter()
        .chain(super::prism::PRISM)
        .chain(super::prism_bass::PRISM_BASS)
        .chain(super::prism_rage::PRISM_RAGE)
        .chain(super::prism_jerk::PRISM_JERK)
        .chain(super::stack::STACK_PRESETS)
        .chain(super::hexfm::HEXFM_PRESETS)
        .chain(super::strand::STRAND_PRESETS)
        .chain(super::grain::GRAIN_PRESETS)
        .chain(super::stepbass::STEPBASS_PRESETS)
        .chain(super::thump::THUMP_PRESETS)
        .chain(super::tines::TINES_PRESETS)
        .chain(super::drawbar::DRAWBAR_PRESETS)
        .chain(super::bellwood::BELLWOOD_PRESETS)
        .chain(super::xenology::XENOLOGY_PRESETS)
        .chain(super::wavetable::WAVETABLE_PRESETS)
        .chain(super::filament::FILAMENT_PRESETS)
        .chain(super::bank::BANK)
        .chain(super::underground::UNDERGROUND)
        .chain(super::underground::GATES)
        .chain(super::character::CHARACTER)
        .chain(super::fx_pack::FX_PACK)
        .chain(super::vocal_pack::VOCAL_PACK)
        .chain(super::reverb_pack::REVERB_PACK)
        .chain(super::vocoder::VOCODER_PRESETS)
        .chain(super::genre_pack::GENRE_PACK)
        .chain(super::stutter::STUTTER_PRESETS)
        .chain(super::slackline::SLACKLINE_PRESETS)
        .chain(
            super::weave::WEAVE_PRESETS
                .iter()
                .map(|woven| &woven.preset),
        )
        .chain(super::motion_pack::MOTION_PACK)
        .chain(
            super::atlas::ATLAS_PRESETS
                .iter()
                .map(|atlas| &atlas.preset),
        )
}

/// Every factory preset, built against the built-in registry.
pub fn factory_presets(registry: &Registry) -> Result<Vec<(FactoryPreset, Preset)>, PresetError> {
    factory_entries()
        .map(|entry| Ok((*entry, entry.build(registry)?)))
        .collect()
}

/// The factory preset with this stable id, such as
/// `Instruments/Synth/Warm Saw Pad`.
pub fn find_factory_preset(id: &str) -> Option<&'static FactoryPreset> {
    factory_entries().find(|entry| entry.id() == id)
}

/// Builds one factory preset against the built-in processors. Factory
/// presets only name built-ins, so no host registry is needed.
pub fn build_factory_preset(entry: &FactoryPreset) -> Result<Preset, PresetError> {
    entry.build(builtins())
}

fn builtins() -> &'static Registry {
    static BUILTINS: OnceLock<Registry> = OnceLock::new();
    BUILTINS.get_or_init(Registry::with_builtins)
}

/// The display name of a built-in processor, or `None` for a hosted plugin
/// or an unknown id.
pub fn builtin_name(id: &ProcessorId) -> Option<&'static str> {
    Some(builtins().get(id)?.info().name.as_str())
}

/// The parameters of a built-in processor set up as `config`, or `None`
/// when `config` names no built-in or the built-in refuses its state.
/// Hosted plugins need the host's registry and are never found here.
pub fn builtin_params(config: &ProcessorConfig) -> Option<Vec<crate::param::ParamDescriptor>> {
    let instance = builtins()
        .get(&config.processor)?
        .create(&config.state)
        .ok()?;
    Some(instance.controller.params().to_vec())
}

pub(super) const fn synth(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: SYNTH_ID,
        folder: "Instruments/Synth",
        name,
        values,
        sample: None,
    }
}

pub(super) const fn triosc(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: TRIOSC_ID,
        folder: "Instruments/Tri Osc",
        name,
        values,
        sample: None,
    }
}

pub(super) const fn kick(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: KICK_ID,
        folder: "Instruments/Bass Drum",
        name,
        values,
        sample: None,
    }
}

pub(super) const fn drums(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: DRUMS_ID,
        folder: "Instruments/Drum Synth",
        name,
        values,
        sample: None,
    }
}

pub(super) const fn fm(
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: FM_ID,
        folder: "Instruments/FM Synth",
        name,
        values,
        sample: None,
    }
}

const fn sampler(
    name: &'static str,
    sample: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor: SAMPLER_ID,
        folder: "Instruments/Sampler",
        name,
        values,
        sample: Some(sample),
    }
}

const fn effect(
    processor: &'static str,
    folder: &'static str,
    name: &'static str,
    values: &'static [(&'static str, f64)],
) -> FactoryPreset {
    FactoryPreset {
        processor,
        folder,
        name,
        values,
        sample: None,
    }
}

const LEAD: &str = "Instruments/Synth/Lead - Soft [A3].wav";
const GLASS: &str = "Instruments/Synth/Pluck - Glass [C4].wav";
const PULSE: &str = "Instruments/Bass/Bass - Pulse [C2].wav";
const SUB: &str = "Instruments/Bass/Bass - Sub [F1].wav";
const ROUND_808: &str = "Drums/808/808 - Round [C1].wav";

// Waves: Synth 0 saw, 1 square, 2 sine. Tri Osc 0 sine, 1 triangle, 2 saw,
// 3 square, 4 noise. Times are milliseconds, cutoffs hertz, gains decibels.
const TABLE: &[FactoryPreset] = &[
    synth(
        "Warm Saw Pad",
        &[
            ("Wave", 0.0),
            ("Attack", 450.0),
            ("Decay", 900.0),
            ("Sustain", 0.8),
            ("Release", 1200.0),
            ("Cutoff", 1800.0),
            ("Resonance", 0.15),
            ("Gain", -10.0),
        ],
    ),
    synth(
        "Pluck Lead",
        &[
            ("Wave", 0.0),
            ("Attack", 1.0),
            ("Decay", 180.0),
            ("Sustain", 0.05),
            ("Release", 140.0),
            ("Cutoff", 5200.0),
            ("Resonance", 0.35),
            ("Gain", -9.0),
        ],
    ),
    synth(
        "Hollow Square",
        &[
            ("Wave", 1.0),
            ("Attack", 6.0),
            ("Decay", 300.0),
            ("Sustain", 0.6),
            ("Release", 250.0),
            ("Cutoff", 2400.0),
            ("Resonance", 0.25),
            ("Gain", -11.0),
        ],
    ),
    synth(
        "Sub Bass",
        &[
            ("Wave", 2.0),
            ("Attack", 3.0),
            ("Decay", 200.0),
            ("Sustain", 0.9),
            ("Release", 90.0),
            ("Cutoff", 800.0),
            ("Resonance", 0.0),
            ("Gain", -6.0),
        ],
    ),
    synth(
        "Reed Bass",
        &[
            ("Wave", 1.0),
            ("Attack", 2.0),
            ("Decay", 260.0),
            ("Sustain", 0.45),
            ("Release", 110.0),
            ("Cutoff", 900.0),
            ("Resonance", 0.45),
            ("Gain", -10.0),
        ],
    ),
    synth(
        "Soft Keys",
        &[
            ("Wave", 2.0),
            ("Attack", 4.0),
            ("Decay", 700.0),
            ("Sustain", 0.35),
            ("Release", 500.0),
            ("Cutoff", 6000.0),
            ("Resonance", 0.1),
            ("Gain", -8.0),
        ],
    ),
    triosc(
        "Fat Unison Lead",
        &[
            ("Osc 1 Wave", 2.0),
            ("Osc 1 Level", 0.7),
            ("Osc 2 Wave", 2.0),
            ("Osc 2 Coarse", 0.0),
            ("Osc 2 Fine (cents)", 8.0),
            ("Osc 2 Level", 0.5),
            ("Osc 3 Wave", 3.0),
            ("Osc 3 Coarse", -12.0),
            ("Osc 3 Level", 0.25),
            ("Unison Voices", 5.0),
            ("Unison Spread (cents)", 24.0),
            ("Cutoff", 4200.0),
            ("Resonance", 0.3),
            ("Filter Envelope Amount", 18.0),
            ("Amp Attack", 5.0),
            ("Amp Decay", 400.0),
            ("Amp Sustain", 0.75),
            ("Amp Release", 260.0),
        ],
    ),
    triosc(
        "Sub Mono Bass",
        &[
            ("Osc 1 Wave", 0.0),
            ("Osc 1 Level", 0.8),
            ("Osc 2 Wave", 1.0),
            ("Osc 2 Coarse", -12.0),
            ("Osc 2 Level", 0.5),
            ("Osc 3 Level", 0.0),
            ("Cutoff", 600.0),
            ("Resonance", 0.2),
            ("Filter Envelope Amount", 12.0),
            ("Filter Decay", 220.0),
            ("Amp Attack", 3.0),
            ("Amp Decay", 300.0),
            ("Amp Sustain", 0.85),
            ("Amp Release", 120.0),
            ("Voice Mode", 1.0),
            ("Glide", 40.0),
        ],
    ),
    triosc(
        "Analog Pad",
        &[
            ("Osc 1 Wave", 2.0),
            ("Osc 2 Wave", 2.0),
            ("Osc 2 Coarse", 0.0),
            ("Osc 2 Fine (cents)", -9.0),
            ("Osc 2 Level", 0.5),
            ("Osc 3 Wave", 1.0),
            ("Osc 3 Coarse", 12.0),
            ("Osc 3 Level", 0.2),
            ("Unison Voices", 3.0),
            ("Unison Spread (cents)", 18.0),
            ("Unison Stereo Width", 0.9),
            ("Amp Attack", 600.0),
            ("Amp Decay", 1200.0),
            ("Amp Sustain", 0.8),
            ("Amp Release", 1400.0),
            ("Cutoff", 1800.0),
            ("Filter Envelope Amount", 8.0),
            ("Filter Attack", 500.0),
        ],
    ),
    triosc(
        "Pluck Arp",
        &[
            ("Osc 1 Wave", 2.0),
            ("Osc 2 Wave", 3.0),
            ("Osc 2 Coarse", -12.0),
            ("Osc 2 Level", 0.3),
            ("Osc 3 Level", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Decay", 220.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 120.0),
            ("Cutoff", 900.0),
            ("Resonance", 0.35),
            ("Filter Envelope Amount", 36.0),
            ("Filter Decay", 180.0),
            ("Filter Sustain", 0.0),
        ],
    ),
    triosc(
        "Acid Mono",
        &[
            ("Osc 1 Wave", 2.0),
            ("Osc 1 Level", 0.8),
            ("Osc 2 Level", 0.0),
            ("Osc 3 Level", 0.0),
            ("Cutoff", 500.0),
            ("Resonance", 0.75),
            ("Filter Envelope Amount", 36.0),
            ("Filter Decay", 220.0),
            ("Filter Sustain", 0.1),
            ("Amp Attack", 2.0),
            ("Amp Decay", 300.0),
            ("Amp Sustain", 0.8),
            ("Amp Release", 90.0),
            ("Voice Mode", 2.0),
            ("Glide", 60.0),
        ],
    ),
    triosc(
        "Glass Bell",
        &[
            ("Osc 1 Wave", 0.0),
            ("Osc 1 Level", 0.6),
            ("Osc 2 Wave", 0.0),
            ("Osc 2 Coarse", 19.0),
            ("Osc 2 Level", 0.3),
            ("Osc 3 Wave", 1.0),
            ("Osc 3 Coarse", 12.0),
            ("Osc 3 Fine (cents)", 0.0),
            ("Osc 3 Level", 0.2),
            ("Amp Attack", 1.0),
            ("Amp Decay", 1800.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 1500.0),
            ("Cutoff", 9000.0),
            ("Resonance", 0.1),
            ("Filter Envelope Amount", 0.0),
        ],
    ),
    triosc(
        "Zap Pluck",
        &[
            ("Osc 1 Wave", 3.0),
            ("Osc 1 Level", 0.6),
            ("Osc 2 Wave", 3.0),
            ("Osc 2 Coarse", 12.0),
            ("Osc 2 Level", 0.15),
            ("Osc 3 Level", 0.0),
            ("Amp Attack", 0.5),
            ("Amp Decay", 260.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 140.0),
            ("Cutoff", 3_500.0),
            ("Resonance", 0.25),
            ("Filter Envelope Amount", 24.0),
            ("Filter Decay", 180.0),
            ("Filter Sustain", 0.0),
            ("Unison Voices", 3.0),
            ("Unison Spread (cents)", 14.0),
            ("Pitch Env Amount", 30.0),
            ("Pitch Env Decay", 35.0),
            ("Pitch Env Curve", 0.6),
            ("Level", 0.5),
        ],
    ),
    kick(
        "Classic 808",
        &[
            ("Pitch Sweep", 24.0),
            ("Sweep Time", 60.0),
            ("Decay", 1400.0),
            ("Click", 0.08),
            ("Distortion", 0.05),
        ],
    ),
    kick(
        "Punchy Kick",
        &[
            ("Pitch Sweep", 32.0),
            ("Sweep Time", 28.0),
            ("Decay", 380.0),
            ("Click", 0.3),
            ("Distortion", 0.2),
        ],
    ),
    kick(
        "Deep Sub",
        &[
            ("Pitch Sweep", 14.0),
            ("Sweep Time", 90.0),
            ("Decay", 1800.0),
            ("Click", 0.02),
            ("Distortion", 0.0),
        ],
    ),
    kick(
        "Hard Techno",
        &[
            ("Pitch Sweep", 40.0),
            ("Sweep Time", 22.0),
            ("Decay", 320.0),
            ("Click", 0.4),
            ("Distortion", 0.55),
        ],
    ),
    kick(
        "Short Thump",
        &[
            ("Pitch Sweep", 20.0),
            ("Sweep Time", 25.0),
            ("Decay", 160.0),
            ("Click", 0.15),
            ("Distortion", 0.1),
        ],
    ),
    kick(
        "Dirty Boom",
        &[
            ("Pitch Sweep", 30.0),
            ("Sweep Time", 45.0),
            ("Decay", 900.0),
            ("Click", 0.2),
            ("Distortion", 0.7),
        ],
    ),
    drums(
        "Standard Kit",
        &[("Tone", 0.55), ("Decay", 1.0), ("Stereo Width", 0.65)],
    ),
    drums(
        "Tight Kit",
        &[("Tone", 0.6), ("Decay", 0.55), ("Stereo Width", 0.4)],
    ),
    drums(
        "Open Kit",
        &[("Tone", 0.5), ("Decay", 1.6), ("Stereo Width", 0.8)],
    ),
    drums(
        "Bright Kit",
        &[("Tone", 0.9), ("Decay", 0.8), ("Stereo Width", 0.6)],
    ),
    drums(
        "Dark Kit",
        &[("Tone", 0.15), ("Decay", 1.2), ("Stereo Width", 0.5)],
    ),
    drums(
        "Wide Room",
        &[("Tone", 0.45), ("Decay", 1.3), ("Stereo Width", 1.0)],
    ),
    sampler("Soft Lead", LEAD, &[("Root Key (MIDI)", 57.0)]),
    sampler(
        "Glass Pluck",
        GLASS,
        &[("Root Key (MIDI)", 60.0), ("Release", 400.0)],
    ),
    sampler(
        "Pulse Bass",
        PULSE,
        &[
            ("Root Key (MIDI)", 36.0),
            ("Attack", 1.0),
            ("Release", 120.0),
            ("Filter Type", 1.0),
            ("Cutoff", 3000.0),
        ],
    ),
    sampler(
        "Sub Bass",
        SUB,
        &[
            ("Root Key (MIDI)", 29.0),
            ("Attack", 2.0),
            ("Sustain", 1.0),
            ("Release", 80.0),
            ("Polyphony", 1.0),
        ],
    ),
    sampler(
        "808 Round",
        ROUND_808,
        &[
            ("Root Key (MIDI)", 24.0),
            ("Release", 200.0),
            ("Polyphony", 1.0),
        ],
    ),
    sampler(
        "Reverse Glass",
        GLASS,
        &[
            ("Root Key (MIDI)", 60.0),
            ("Reverse", 1.0),
            ("Attack", 5.0),
            ("Release", 600.0),
        ],
    ),
    sampler(
        "Looped Pad",
        LEAD,
        &[
            ("Root Key (MIDI)", 57.0),
            ("Loop", 1.0),
            ("Attack", 400.0),
            ("Sustain", 1.0),
            ("Release", 1500.0),
            ("Filter Type", 1.0),
            ("Cutoff", 2200.0),
        ],
    ),
    fm(
        "Electric Piano",
        &[
            ("Carrier Ratio", 1.0),
            ("Modulator Ratio", 1.0),
            ("FM Depth", 1.1),
            ("Mod Decay", 600.0),
            ("Mod Sustain", 0.1),
            ("Amp Attack", 2.0),
            ("Amp Decay", 1400.0),
            ("Amp Sustain", 0.25),
            ("Amp Release", 400.0),
            ("Velocity Brightness", 0.7),
        ],
    ),
    fm(
        "Glass Bell",
        &[
            ("Carrier Ratio", 1.0),
            ("Modulator Ratio", 3.5),
            ("FM Depth", 2.2),
            ("Mod Decay", 1800.0),
            ("Mod Sustain", 0.0),
            ("Amp Decay", 2600.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 1800.0),
        ],
    ),
    fm(
        "FM Bass",
        &[
            ("Carrier Ratio", 1.0),
            ("Modulator Ratio", 1.0),
            ("FM Depth", 3.0),
            ("Mod Decay", 180.0),
            ("Mod Sustain", 0.3),
            ("Amp Attack", 1.5),
            ("Amp Decay", 300.0),
            ("Amp Sustain", 0.6),
            ("Amp Release", 90.0),
        ],
    ),
    fm(
        "Metal Pluck",
        &[
            ("Carrier Ratio", 1.0),
            ("Modulator Ratio", 5.0),
            ("FM Depth", 3.0),
            ("Mod Decay", 120.0),
            ("Mod Sustain", 0.0),
            ("Amp Attack", 1.0),
            ("Amp Decay", 450.0),
            ("Amp Sustain", 0.0),
            ("Amp Release", 300.0),
        ],
    ),
    fm(
        "Brass Stab",
        &[
            ("Carrier Ratio", 1.0),
            ("Modulator Ratio", 1.0),
            ("FM Depth", 2.2),
            ("Mod Attack", 40.0),
            ("Mod Decay", 400.0),
            ("Mod Sustain", 0.5),
            ("Amp Attack", 30.0),
            ("Amp Decay", 400.0),
            ("Amp Sustain", 0.7),
            ("Amp Release", 180.0),
        ],
    ),
    fm(
        "Soft Organ",
        &[
            ("Carrier Ratio", 2.0),
            ("Modulator Ratio", 1.0),
            ("FM Depth", 0.6),
            ("Mod Sustain", 0.6),
            ("Amp Attack", 8.0),
            ("Amp Decay", 200.0),
            ("Amp Sustain", 0.9),
            ("Amp Release", 120.0),
        ],
    ),
    effect(
        REVERB_ID,
        "Effects/Reverb",
        "Small Room",
        &[
            ("Size", 0.25),
            ("Decay", 600.0),
            ("Damping", 0.6),
            ("Predelay", 4.0),
            ("Early", 0.5),
            ("Mix", 0.22),
        ],
    ),
    effect(
        REVERB_ID,
        "Effects/Reverb",
        "Large Hall",
        &[
            ("Size", 0.8),
            ("Decay", 4800.0),
            ("Damping", 0.45),
            ("Predelay", 25.0),
            ("Mix", 0.3),
        ],
    ),
    effect(
        REVERB_ID,
        "Effects/Reverb",
        "Bright Plate",
        &[
            ("Size", 0.5),
            ("Decay", 2200.0),
            ("Damping", 0.2),
            ("Predelay", 8.0),
            ("Mix", 0.28),
        ],
    ),
    effect(
        REVERB_ID,
        "Effects/Reverb",
        "Huge Space",
        &[
            ("Size", 1.0),
            ("Decay", 12000.0),
            ("Damping", 0.5),
            ("Predelay", 40.0),
            ("Diffusion", 0.7),
            ("Mod depth", 0.5),
            ("Mix", 0.4),
        ],
    ),
    effect(
        DELAY_ID,
        "Effects/Delay",
        "Quarter Echo",
        &[("Sync", 6.0), ("Feedback", 0.4), ("Mix", 0.3)],
    ),
    effect(
        DELAY_ID,
        "Effects/Delay",
        "Dotted Eighth Ping-pong",
        &[
            ("Sync", 4.0),
            ("Feedback", 0.45),
            ("Mix", 0.3),
            ("Ping-pong", 1.0),
        ],
    ),
    effect(
        DELAY_ID,
        "Effects/Delay",
        "Slapback",
        &[
            ("Sync", 0.0),
            ("Time", 110.0),
            ("Feedback", 0.12),
            ("Mix", 0.25),
        ],
    ),
    effect(
        DELAY_ID,
        "Effects/Delay",
        "Dub Tape",
        &[
            ("Sync", 0.0),
            ("Time", 420.0),
            ("Feedback", 0.62),
            ("Mix", 0.35),
            ("Feedback low-pass", 3200.0),
            ("Feedback high-pass", 200.0),
            ("Mod rate", 0.4),
            ("Mod depth", 1.5),
            ("Drive", 6.0),
        ],
    ),
    effect(
        COMPRESSOR_ID,
        "Effects/Compressor",
        "Gentle Glue",
        &[
            ("Threshold", -14.0),
            ("Ratio", 2.0),
            ("Attack", 30.0),
            ("Release", 180.0),
            ("Knee", 8.0),
            ("Makeup", 2.0),
        ],
    ),
    effect(
        COMPRESSOR_ID,
        "Effects/Compressor",
        "Punchy Drums",
        &[
            ("Threshold", -20.0),
            ("Ratio", 4.0),
            ("Attack", 15.0),
            ("Release", 90.0),
            ("Knee", 4.0),
            ("Makeup", 4.0),
        ],
    ),
    effect(
        COMPRESSOR_ID,
        "Effects/Compressor",
        "Vocal Leveler",
        &[
            ("Threshold", -22.0),
            ("Ratio", 3.5),
            ("Attack", 8.0),
            ("Release", 140.0),
            ("Knee", 10.0),
            ("Makeup", 5.0),
        ],
    ),
    effect(
        COMPRESSOR_ID,
        "Effects/Compressor",
        "Heavy Squash",
        &[
            ("Threshold", -30.0),
            ("Ratio", 10.0),
            ("Attack", 3.0),
            ("Release", 60.0),
            ("Knee", 3.0),
            ("Makeup", 10.0),
        ],
    ),
    effect(
        EQ_ID,
        "Effects/Equalizer",
        "Bass Boost",
        &[
            ("Low shelf freq", 100.0),
            ("Low shelf gain", 5.0),
            ("Peak 1 gain", -2.0),
        ],
    ),
    effect(
        EQ_ID,
        "Effects/Equalizer",
        "Presence",
        &[
            ("Peak 3 freq", 4000.0),
            ("Peak 3 gain", 4.0),
            ("High shelf gain", 3.0),
            ("Low cut on", 1.0),
            ("Low cut freq", 40.0),
        ],
    ),
    effect(
        EQ_ID,
        "Effects/Equalizer",
        "Air",
        &[
            ("High shelf freq", 10000.0),
            ("High shelf gain", 5.0),
            ("Low cut on", 1.0),
            ("Low cut freq", 40.0),
        ],
    ),
    effect(
        EQ_ID,
        "Effects/Equalizer",
        "Telephone",
        &[
            ("Low cut on", 1.0),
            ("Low cut freq", 400.0),
            ("High cut on", 1.0),
            ("High cut freq", 3400.0),
            ("Peak 2 freq", 1500.0),
            ("Peak 2 gain", 4.0),
            ("Output", 3.0),
        ],
    ),
    effect(
        DISTORTION_ID,
        "Effects/Distortion",
        "Warm Tube",
        &[
            ("Shape", 3.0),
            ("Drive", 10.0),
            ("Tone", 9000.0),
            ("Output", -3.0),
        ],
    ),
    effect(
        DISTORTION_ID,
        "Effects/Distortion",
        "Fuzz",
        &[
            ("Shape", 2.0),
            ("Drive", 28.0),
            ("Tone", 5000.0),
            ("Output", -8.0),
        ],
    ),
    effect(
        DISTORTION_ID,
        "Effects/Distortion",
        "Bit Crush",
        &[
            ("Shape", 0.0),
            ("Bits", 8.0),
            ("Downsample", 4.0),
            ("Mix", 0.8),
        ],
    ),
    effect(
        DISTORTION_ID,
        "Effects/Distortion",
        "Crunch",
        &[
            ("Shape", 1.0),
            ("Drive", 18.0),
            ("Tone", 12000.0),
            ("Output", -5.0),
            ("Mix", 0.7),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Master Glue",
        &[
            ("Input", 2.0),
            ("Band 1 Threshold", -18.0),
            ("Band 1 Ratio", 2.0),
            ("Band 1 Attack", 30.0),
            ("Band 1 Release", 200.0),
            ("Band 2 Threshold", -16.0),
            ("Band 2 Ratio", 2.0),
            ("Band 2 Attack", 20.0),
            ("Band 3 Threshold", -18.0),
            ("Band 3 Ratio", 2.0),
            ("Band 3 Release", 120.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Loud Master",
        &[
            ("Input", 6.0),
            ("Bands", 4.0),
            ("Crossover 1", 120.0),
            ("Crossover 2", 1000.0),
            ("Crossover 3", 6000.0),
            ("Lookahead", 3.0),
            ("Ceiling", -0.5),
            ("Band 1 Threshold", -20.0),
            ("Band 1 Ratio", 4.0),
            ("Band 1 Limit", 1.0),
            ("Band 2 Threshold", -18.0),
            ("Band 3 Threshold", -18.0),
            ("Band 4 Threshold", -20.0),
            ("Band 4 Ratio", 4.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Tame Lows",
        &[
            ("Band 1 Threshold", -24.0),
            ("Band 1 Ratio", 6.0),
            ("Band 1 Attack", 20.0),
            ("Band 1 Release", 200.0),
            ("Band 2 Threshold", 0.0),
            ("Band 2 Ratio", 1.0),
            ("Band 3 Threshold", 0.0),
            ("Band 3 Ratio", 1.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "De-Harsh",
        &[
            ("Bands", 5.0),
            ("Band 1 Threshold", 0.0),
            ("Band 2 Threshold", 0.0),
            ("Band 3 Threshold", 0.0),
            ("Band 4 Threshold", -26.0),
            ("Band 4 Ratio", 4.0),
            ("Band 4 Attack", 2.0),
            ("Band 4 Release", 80.0),
            ("Band 5 Threshold", 0.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Over the Top",
        &[
            ("Output", -6.0),
            ("Crossover 1", 90.0),
            ("Crossover 2", 2500.0),
            ("Ceiling", -0.5),
            ("Depth", 0.6),
            ("Band 1 Threshold", -34.0),
            ("Band 1 Ratio", 20.0),
            ("Band 1 Attack", 48.0),
            ("Band 1 Release", 280.0),
            ("Band 1 Gain", 8.0),
            ("Band 1 Upward", 0.75),
            ("Band 1 Up Threshold", -41.0),
            ("Band 2 Threshold", -30.0),
            ("Band 2 Ratio", 20.0),
            ("Band 2 Attack", 22.0),
            ("Band 2 Release", 280.0),
            ("Band 2 Gain", 5.0),
            ("Band 2 Upward", 0.75),
            ("Band 2 Up Threshold", -42.0),
            ("Band 3 Threshold", -35.0),
            ("Band 3 Ratio", 20.0),
            ("Band 3 Attack", 13.0),
            ("Band 3 Release", 130.0),
            ("Band 3 Gain", 8.0),
            ("Band 3 Upward", 0.75),
            ("Band 3 Up Threshold", -41.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Gentle Master",
        &[
            ("Bands", 4.0),
            ("Crossover 1", 120.0),
            ("Crossover 2", 800.0),
            ("Crossover 3", 5000.0),
            ("Ceiling", -1.0),
            ("Band 1 Threshold", -20.0),
            ("Band 1 Ratio", 1.8),
            ("Band 1 Attack", 40.0),
            ("Band 1 Release", 250.0),
            ("Band 1 Knee", 12.0),
            ("Band 2 Threshold", -20.0),
            ("Band 2 Ratio", 1.5),
            ("Band 2 Attack", 30.0),
            ("Band 2 Release", 200.0),
            ("Band 2 Knee", 12.0),
            ("Band 3 Threshold", -22.0),
            ("Band 3 Ratio", 1.5),
            ("Band 3 Attack", 20.0),
            ("Band 3 Release", 160.0),
            ("Band 3 Knee", 12.0),
            ("Band 4 Threshold", -24.0),
            ("Band 4 Ratio", 1.6),
            ("Band 4 Attack", 10.0),
            ("Band 4 Release", 120.0),
            ("Band 4 Knee", 12.0),
            ("Band 4 Gain", 0.5),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "Vocal De-Harsh",
        &[
            ("Bands", 4.0),
            ("Crossover 1", 250.0),
            ("Crossover 2", 2200.0),
            ("Crossover 3", 5500.0),
            ("Lookahead", 2.0),
            ("Band 1 Bypass", 1.0),
            ("Band 2 Bypass", 1.0),
            ("Band 3 Threshold", -30.0),
            ("Band 3 Ratio", 4.0),
            ("Band 3 Attack", 1.5),
            ("Band 3 Release", 60.0),
            ("Band 3 Knee", 8.0),
            ("Band 4 Threshold", -34.0),
            ("Band 4 Ratio", 2.5),
            ("Band 4 Attack", 0.8),
            ("Band 4 Release", 50.0),
            ("Band 4 Knee", 8.0),
        ],
    ),
    effect(
        MULTIBAND_ID,
        "Effects/Multiband Dynamics",
        "808 Tame",
        &[
            ("Crossover 1", 90.0),
            ("Crossover 2", 400.0),
            ("Lookahead", 4.0),
            ("Band 1 Threshold", -18.0),
            ("Band 1 Ratio", 6.0),
            ("Band 1 Attack", 15.0),
            ("Band 1 Release", 180.0),
            ("Band 1 Knee", 6.0),
            ("Band 1 Gain", 1.0),
            ("Band 2 Threshold", -24.0),
            ("Band 2 Ratio", 4.0),
            ("Band 2 Attack", 8.0),
            ("Band 2 Release", 140.0),
            ("Band 2 Upward", 0.25),
            ("Band 2 Up Threshold", -36.0),
            ("Band 2 Gain", 1.5),
            ("Band 3 Bypass", 1.0),
        ],
    ),
    effect(
        TRISQUASH_ID,
        "Effects/Tri-Squash",
        "Lead Squash",
        &[
            ("Depth", 0.6),
            ("Time", 0.35),
            ("High Gain", 2.0),
            ("Output", -2.0),
        ],
    ),
    effect(
        TRISQUASH_ID,
        "Effects/Tri-Squash",
        "808 Squash",
        &[
            ("Depth", 0.45),
            ("Time", 0.6),
            ("Low Up Ratio", 1.5),
            ("Mid Gain", 2.0),
            ("High Gain", 3.0),
            ("Output", -1.5),
        ],
    ),
    effect(
        TRISQUASH_ID,
        "Effects/Tri-Squash",
        "Beat Squash",
        &[("Depth", 0.35), ("Time", 0.5), ("Mix", 0.6)],
    ),
    effect(
        MAXIMIZER_ID,
        "Effects/Loudness Maximizer",
        "Gentle Polish",
        &[("Amount", 0.3), ("Style", 0.0)],
    ),
    effect(
        MAXIMIZER_ID,
        "Effects/Loudness Maximizer",
        "Club Punch",
        &[("Amount", 0.7), ("Style", 1.0), ("Ceiling", -0.5)],
    ),
    effect(
        MAXIMIZER_ID,
        "Effects/Loudness Maximizer",
        "Airy Lift",
        &[("Amount", 0.5), ("Style", 2.0)],
    ),
    effect(
        MAXIMIZER_ID,
        "Effects/Loudness Maximizer",
        "Warm Weight",
        &[("Amount", 0.6), ("Style", 3.0)],
    ),
    effect(
        SOFT_CLIPPER_ID,
        "Effects/Soft Clipper",
        "Gentle Ceiling",
        &[("Threshold", -1.0), ("Knee", 6.0), ("Oversampling", 2.0)],
    ),
    effect(
        SOFT_CLIPPER_ID,
        "Effects/Soft Clipper",
        "Drum Bus Clip",
        &[
            ("Input", 6.0),
            ("Threshold", -6.0),
            ("Knee", 3.0),
            ("Oversampling", 1.0),
        ],
    ),
    effect(
        SOFT_CLIPPER_ID,
        "Effects/Soft Clipper",
        "Hard Edge",
        &[("Threshold", -3.0), ("Knee", 0.0), ("Oversampling", 2.0)],
    ),
    effect(
        TRANSIENT_ID,
        "Effects/Transient Shaper",
        "Snappy Drums",
        &[("Attack", 8.0), ("Sustain", -3.0), ("Sensitivity", 0.6)],
    ),
    effect(
        TRANSIENT_ID,
        "Effects/Transient Shaper",
        "Tighten Tails",
        &[("Sustain", -10.0)],
    ),
    effect(
        TRANSIENT_ID,
        "Effects/Transient Shaper",
        "Soften Attack",
        &[("Attack", -9.0), ("Sensitivity", 0.4)],
    ),
    effect(
        TRANSIENT_ID,
        "Effects/Transient Shaper",
        "Room Bloom",
        &[("Attack", -2.0), ("Sustain", 9.0)],
    ),
    effect(
        DESCANT_ID,
        "Effects/Descant",
        "Thirds Above",
        &[("Correction", 0.4), ("Voice 1 Pan", 0.0)],
    ),
    effect(
        DESCANT_ID,
        "Effects/Descant",
        "Octave Stack",
        &[
            ("Voice 1 Mode", 1.0),
            ("Voice 1 Semitones", 12.0),
            ("Voice 1 Level", -10.0),
            ("Voice 1 Pan", 0.0),
            ("Voice 2 On", 1.0),
            ("Voice 2 Mode", 1.0),
            ("Voice 2 Semitones", -12.0),
            ("Voice 2 Level", -7.0),
            ("Voice 2 Pan", 0.0),
        ],
    ),
    effect(
        DESCANT_ID,
        "Effects/Descant",
        "Choir 4",
        &[
            ("Correction", 0.5),
            ("Glide", 40.0),
            ("Voice 1 Level", -8.0),
            ("Voice 1 Detune", 6.0),
            ("Voice 1 Delay", 14.0),
            ("Voice 2 On", 1.0),
            ("Voice 2 Level", -9.0),
            ("Voice 2 Formant", 0.5),
            ("Voice 2 Detune", -7.0),
            ("Voice 2 Delay", 23.0),
            ("Voice 3 On", 1.0),
            ("Voice 3 Level", -9.0),
            ("Voice 3 Formant", -0.5),
            ("Voice 3 Detune", 9.0),
            ("Voice 3 Delay", 31.0),
            ("Voice 4 On", 1.0),
            ("Voice 4 Level", -10.0),
            ("Voice 4 Formant", -1.0),
            ("Voice 4 Detune", -5.0),
            ("Voice 4 Delay", 19.0),
        ],
    ),
    effect(
        DESCANT_ID,
        "Effects/Descant",
        "Played Chords",
        &[
            ("Source", 1.0),
            ("Correction", 0.3),
            ("Voice 2 On", 1.0),
            ("Voice 3 On", 1.0),
            ("Voice 4 On", 1.0),
        ],
    ),
    effect(
        PITCH_CORRECTOR_ID,
        "Effects/Pitch Corrector",
        "Hard Snap",
        &[("Speed", 0.0)],
    ),
    effect(
        PITCH_CORRECTOR_ID,
        "Effects/Pitch Corrector",
        "Natural Vocal",
        &[("Scale", 1.0), ("Speed", 60.0), ("Humanize", 0.5)],
    ),
    effect(
        PITCH_CORRECTOR_ID,
        "Effects/Pitch Corrector",
        "Gentle Minor",
        &[
            ("Key", 9.0),
            ("Scale", 2.0),
            ("Speed", 120.0),
            ("Humanize", 0.7),
        ],
    ),
    effect(
        PITCH_CORRECTOR_ID,
        "Effects/Pitch Corrector",
        "Live Vocal Monitor",
        &[
            ("Scale", 1.0),
            ("Speed", 15.0),
            ("Humanize", 0.3),
            ("Low latency", 1.0),
        ],
    ),
    effect(
        PITCH_CORRECTOR_ID,
        "Effects/Pitch Corrector",
        "MIDI Melody",
        &[("Target", 1.0), ("Speed", 10.0), ("Humanize", 0.2)],
    ),
    effect(
        PITCH_SHIFTER_ID,
        "Effects/Pitch Shifter",
        "Octave Up Natural",
        &[("Pitch", 12.0), ("Keep formants", 1.0)],
    ),
    effect(
        PITCH_SHIFTER_ID,
        "Effects/Pitch Shifter",
        "Deep Voice",
        &[("Pitch", -5.0), ("Keep formants", 1.0), ("Formant", -3.0)],
    ),
    effect(
        PITCH_SHIFTER_ID,
        "Effects/Pitch Shifter",
        "Small Voice",
        &[("Keep formants", 1.0), ("Formant", 5.0)],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "De-Esser",
        &[
            ("Band 7 Frequency", 6800.0),
            ("Band 7 Q", 1.4),
            ("Band 7 Dynamics", 1.0),
            ("Band 7 Threshold", -32.0),
            ("Band 7 Ratio", 6.0),
            ("Band 7 Attack", 0.5),
            ("Band 7 Release", 60.0),
            ("Band 7 Range", -9.0),
            ("Band 8 Frequency", 10500.0),
            ("Band 8 Dynamics", 1.0),
            ("Band 8 Threshold", -36.0),
            ("Band 8 Ratio", 3.0),
            ("Band 8 Attack", 0.5),
            ("Band 8 Release", 50.0),
            ("Band 8 Range", -4.0),
        ],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "Vocal Resonance Tamer",
        &[
            ("Band 1 Shape", 3.0),
            ("Band 1 Frequency", 85.0),
            ("Band 3 Frequency", 280.0),
            ("Band 3 Q", 1.6),
            ("Band 3 Dynamics", 1.0),
            ("Band 3 Threshold", -26.0),
            ("Band 3 Ratio", 4.0),
            ("Band 3 Attack", 8.0),
            ("Band 3 Release", 140.0),
            ("Band 3 Range", -6.0),
            ("Band 5 Frequency", 1100.0),
            ("Band 5 Q", 3.0),
            ("Band 5 Dynamics", 1.0),
            ("Band 5 Threshold", -28.0),
            ("Band 5 Ratio", 5.0),
            ("Band 5 Attack", 5.0),
            ("Band 5 Release", 100.0),
            ("Band 5 Range", -5.0),
            ("Band 6 Frequency", 3200.0),
            ("Band 6 Q", 2.5),
            ("Band 6 Dynamics", 1.0),
            ("Band 6 Threshold", -30.0),
            ("Band 6 Ratio", 5.0),
            ("Band 6 Attack", 3.0),
            ("Band 6 Release", 80.0),
            ("Band 6 Range", -6.0),
            ("Band 8 Frequency", 11000.0),
            ("Band 8 Gain", 1.5),
        ],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "Kick Ducks Bass",
        &[
            ("Band 1 Shape", 0.0),
            ("Band 1 Frequency", 55.0),
            ("Band 1 Q", 0.9),
            ("Band 1 Dynamics", 1.0),
            ("Band 1 Threshold", -30.0),
            ("Band 1 Ratio", 8.0),
            ("Band 1 Attack", 1.0),
            ("Band 1 Release", 90.0),
            ("Band 1 Range", -9.0),
            ("Band 1 Key", 1.0),
            ("Band 2 Frequency", 110.0),
            ("Band 2 Q", 1.2),
            ("Band 2 Dynamics", 1.0),
            ("Band 2 Threshold", -30.0),
            ("Band 2 Ratio", 4.0),
            ("Band 2 Attack", 1.0),
            ("Band 2 Release", 80.0),
            ("Band 2 Range", -4.0),
            ("Band 2 Key", 1.0),
        ],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "Even Low End",
        &[
            ("Band 1 Frequency", 70.0),
            ("Band 1 Dynamics", 1.0),
            ("Band 1 Threshold", -20.0),
            ("Band 1 Ratio", 4.0),
            ("Band 1 Attack", 25.0),
            ("Band 1 Release", 200.0),
            ("Band 1 Range", -6.0),
            ("Band 2 Frequency", 200.0),
            ("Band 2 Q", 0.9),
            ("Band 2 Dynamics", 1.0),
            ("Band 2 Threshold", -22.0),
            ("Band 2 Ratio", 3.0),
            ("Band 2 Attack", 15.0),
            ("Band 2 Release", 160.0),
            ("Band 2 Range", -4.0),
            ("Band 4 Shape", 3.0),
            ("Band 4 Frequency", 110.0),
            ("Band 4 Slope", 1.0),
            ("Band 4 Channel", 2.0),
        ],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "Mix Bus Air",
        &[
            ("Band 8 Frequency", 9000.0),
            ("Band 8 Gain", 1.5),
            ("Band 8 Channel", 2.0),
            ("Band 8 Dynamics", 2.0),
            ("Band 8 Threshold", -40.0),
            ("Band 8 Ratio", 3.0),
            ("Band 8 Attack", 30.0),
            ("Band 8 Release", 250.0),
            ("Band 8 Range", 2.0),
            ("Band 6 Frequency", 3000.0),
            ("Band 6 Q", 0.7),
            ("Band 6 Channel", 1.0),
            ("Band 6 Dynamics", 1.0),
            ("Band 6 Threshold", -28.0),
            ("Band 6 Ratio", 2.0),
            ("Band 6 Attack", 15.0),
            ("Band 6 Release", 150.0),
            ("Band 6 Range", -2.0),
            ("Band 1 Frequency", 60.0),
            ("Band 1 Gain", 1.0),
        ],
    ),
    effect(
        TIDELINE_ID,
        "Effects/Tideline",
        "Snare Snap",
        &[
            ("Band 3 Frequency", 200.0),
            ("Band 3 Q", 1.2),
            ("Band 3 Gain", 1.5),
            ("Band 6 Frequency", 3800.0),
            ("Band 6 Q", 0.8),
            ("Band 6 Dynamics", 1.0),
            ("Band 6 Threshold", -30.0),
            ("Band 6 Ratio", 6.0),
            ("Band 6 Attack", 0.5),
            ("Band 6 Release", 70.0),
            ("Band 6 Range", 6.0),
            ("Band 4 Frequency", 600.0),
            ("Band 4 Q", 1.5),
            ("Band 4 Gain", -2.5),
        ],
    ),
];
