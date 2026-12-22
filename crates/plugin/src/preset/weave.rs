//! Factory chains for Weave and Weave Synth. A row lists the plugins, the
//! cables and what each macro moves, by parameter name and plain value.
//! Nodes are placed by how far they sit from the input.

use super::factory::FactoryPreset;
use super::types::PresetError;
use crate::builtin::{
    CHORUS_ID, COMPRESSOR_ID, CRUSHER_ID, DELAY_ID, DUSTDECK_ID, FILTER_ID, FORMANT_ID, GRIT_ID,
    PITCH_SHIFTER_ID, PLATE_ID, SHIMMER_ID, SYNTH_ID, TAPE_ID, TINES_ID, TRANSIENT_ID, TRIOSC_ID,
    WEAVE_ID, WEAVE_SYNTH_ID,
};
use crate::chain::{CableEnds, Chain, ChainError, MacroCurve, MacroLink, NodeId, NodeKind, Port};
use crate::param::ParamDescriptor;
use crate::registry::{ProcessorKind, Registry};
use crate::state::{ParamValue, ProcessorConfig, ProcessorId, ProcessorState};

use MacroCurve::{FastStart, Linear, SlowStart};
use WovenNode::{Plugin, Transpose};

const EFFECT_FOLDER: &str = "Effects/Weave";
const SYNTH_FOLDER: &str = "Instruments/Weave Synth";

/// Ends of a cable that are not plugins.
const INPUT: u32 = NodeId::INPUT.0;
const OUTPUT: u32 = NodeId::OUTPUT.0;

/// The place of the first node, and the steps between columns and rows.
const FIRST_AT: [f32; 2] = [24.0, 40.0];
const COLUMN_STEP: f32 = 170.0;
const ROW_STEP: f32 = 96.0;

/// A node of a factory chain. The first one listed has id 2.
enum WovenNode {
    /// Processor id, parameters by name, wet share.
    Plugin(&'static str, &'static [(&'static str, f64)], f32),
    /// Every key, transposed.
    Transpose(i8),
}

/// What a macro moves: node, parameter name, plain value at 0 and at 1.
type WovenLink = (u32, &'static str, f64, f64, MacroCurve);

/// A Weave preset: its macro values and the chain they turn.
pub(super) struct WovenPreset {
    /// Values of the macros, as for any factory preset.
    pub(super) preset: FactoryPreset,
    macros: &'static [(&'static str, &'static [WovenLink])],
    nodes: &'static [WovenNode],
    /// From, to, gain in decibels. Notes or audio follows from the nodes.
    cables: &'static [(u32, u32, f32)],
}

const fn preset(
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

// Delay sync 4 is 1/8 dotted. Shimmer pitch 0 is +12. Filter mode 0 is low
// pass, 1 high pass. Tri Osc waves: 1 triangle, 2 saw. Synth wave 2 is sine.
pub(super) const WEAVE_PRESETS: &[WovenPreset] = &[
    WovenPreset {
        preset: preset(
            WEAVE_ID,
            EFFECT_FOLDER,
            "Vocal Chop Shop",
            &[
                ("M1 Throat", 0.5),
                ("M2 Octave", 1.0),
                ("M3 Echo", 0.45),
                ("M4 Space", 0.4),
                ("M5 Squash", 0.5),
                ("M6 Thin", 0.25),
            ],
        ),
        macros: &[
            ("Throat", &[(2, "Formant", -7.0, 7.0, Linear)]),
            ("Octave", &[(5, "Pitch", 0.0, 12.0, Linear)]),
            (
                "Echo",
                &[
                    (6, "Mix", 0.0, 0.8, Linear),
                    (6, "Feedback", 0.15, 0.7, SlowStart),
                ],
            ),
            (
                "Space",
                &[
                    (7, "Mix", 0.0, 0.7, Linear),
                    (7, "Decay", 600.0, 6_000.0, SlowStart),
                ],
            ),
            (
                "Squash",
                &[
                    (4, "Threshold", 0.0, -36.0, Linear),
                    (4, "Makeup", 0.0, 9.0, Linear),
                ],
            ),
            ("Thin", &[(3, "Cutoff", 60.0, 900.0, Linear)]),
        ],
        nodes: &[
            Plugin(FORMANT_ID, &[], 1.0),
            Plugin(FILTER_ID, &[("Mode", 1.0), ("Resonance", 0.1)], 1.0),
            Plugin(
                COMPRESSOR_ID,
                &[("Ratio", 5.0), ("Attack", 4.0), ("Release", 90.0)],
                1.0,
            ),
            Plugin(PITCH_SHIFTER_ID, &[("Keep formants", 1.0)], 1.0),
            Plugin(
                DELAY_ID,
                &[
                    ("Sync", 4.0),
                    ("Ping-pong", 1.0),
                    ("Feedback low-pass", 5_200.0),
                    ("Feedback high-pass", 320.0),
                ],
                1.0,
            ),
            Plugin(PLATE_ID, &[("Predelay", 24.0), ("Damping", 0.35)], 1.0),
        ],
        cables: &[
            (INPUT, 2, 0.0),
            (2, 3, 0.0),
            (3, 4, 0.0),
            (4, 5, 0.0),
            (4, 7, 0.0),
            (5, 6, 0.0),
            (6, OUTPUT, -10.0),
            (7, OUTPUT, 0.0),
        ],
    },
    WovenPreset {
        preset: preset(
            WEAVE_ID,
            EFFECT_FOLDER,
            "Parallel Drum Crush",
            &[
                ("M1 Smash", 0.6),
                ("M2 Grit", 0.4),
                ("M3 Crush", 0.35),
                ("M4 Snap", 0.4),
                ("M5 Dark", 0.3),
            ],
        ),
        macros: &[
            (
                "Smash",
                &[
                    (3, "Threshold", 0.0, -42.0, Linear),
                    (3, "Makeup", 0.0, 12.0, Linear),
                ],
            ),
            ("Grit", &[(4, "Drive", 0.0, 20.0, SlowStart)]),
            (
                "Crush",
                &[
                    (5, "Bits", 14.0, 4.0, FastStart),
                    (5, "Rate", 32_000.0, 4_000.0, Linear),
                ],
            ),
            ("Snap", &[(2, "Attack", 0.0, 12.0, Linear)]),
            ("Dark", &[(6, "Cutoff", 16_000.0, 1_200.0, Linear)]),
        ],
        nodes: &[
            Plugin(TRANSIENT_ID, &[("Sustain", -2.0)], 1.0),
            Plugin(
                COMPRESSOR_ID,
                &[("Ratio", 12.0), ("Attack", 1.5), ("Release", 70.0)],
                1.0,
            ),
            Plugin(GRIT_ID, &[("Shape", 2.0)], 1.0),
            Plugin(CRUSHER_ID, &[], 1.0),
            Plugin(FILTER_ID, &[("Resonance", 0.15)], 1.0),
        ],
        cables: &[
            (INPUT, OUTPUT, -2.0),
            (INPUT, 2, 0.0),
            (2, 3, 0.0),
            (3, 4, 0.0),
            (4, OUTPUT, -9.0),
            (INPUT, 5, 0.0),
            (5, 6, 0.0),
            (6, OUTPUT, -14.0),
        ],
    },
    WovenPreset {
        preset: preset(
            WEAVE_ID,
            EFFECT_FOLDER,
            "Attic Tape",
            &[
                ("M1 Age", 0.45),
                ("M2 Wobble", 0.35),
                ("M3 Dust", 0.3),
                ("M4 Warmth", 0.4),
                ("M5 Room", 0.25),
            ],
        ),
        macros: &[
            (
                "Age",
                &[
                    (3, "Wear", 0.0, 0.8, Linear),
                    (4, "Cutoff", 15_000.0, 2_200.0, Linear),
                ],
            ),
            (
                "Wobble",
                &[
                    (2, "Wow", 0.0, 0.7, SlowStart),
                    (2, "Flutter", 0.0, 0.5, SlowStart),
                    (3, "Stereo wobble", 0.0, 0.5, Linear),
                ],
            ),
            (
                "Dust",
                &[
                    (3, "Crackle", 0.0, 0.7, Linear),
                    (3, "Hiss", 0.0, 0.5, SlowStart),
                    (3, "Dust", 0.0, 0.6, Linear),
                ],
            ),
            (
                "Warmth",
                &[
                    (2, "Drive", 0.0, 14.0, Linear),
                    (2, "Output", 0.0, -5.0, Linear),
                ],
            ),
            ("Room", &[(5, "Decay", 300.0, 3_500.0, Linear)]),
        ],
        nodes: &[
            Plugin(TAPE_ID, &[("Head bump", 2.5)], 1.0),
            Plugin(DUSTDECK_ID, &[("Tape speed", 1.0)], 1.0),
            Plugin(FILTER_ID, &[("Resonance", 0.08)], 1.0),
            Plugin(PLATE_ID, &[("Damping", 0.7), ("Mix", 1.0)], 1.0),
        ],
        cables: &[
            (INPUT, 2, 0.0),
            (2, 3, 0.0),
            (3, 4, 0.0),
            (4, OUTPUT, 0.0),
            (4, 5, 0.0),
            (5, OUTPUT, -16.0),
        ],
    },
    WovenPreset {
        preset: preset(
            WEAVE_SYNTH_ID,
            SYNTH_FOLDER,
            "Shimmer Pad",
            &[
                ("M1 Bright", 0.4),
                ("M2 Swell", 0.45),
                ("M3 Shimmer", 0.5),
                ("M4 Motion", 0.4),
                ("M5 Glass", 0.35),
                ("Output", -4.0),
            ],
        ),
        macros: &[
            (
                "Bright",
                &[
                    (2, "Cutoff", 500.0, 9_000.0, Linear),
                    (7, "Damping", 0.7, 0.1, Linear),
                ],
            ),
            (
                "Swell",
                &[
                    (2, "Amp Attack", 40.0, 2_500.0, Linear),
                    (2, "Amp Release", 400.0, 4_000.0, Linear),
                    (4, "Attack", 60.0, 3_000.0, Linear),
                ],
            ),
            (
                "Shimmer",
                &[
                    (7, "Amount", 0.0, 0.85, Linear),
                    (7, "Decay", 3_000.0, 16_000.0, SlowStart),
                ],
            ),
            (
                "Motion",
                &[
                    (6, "Depth", 0.1, 0.8, Linear),
                    (6, "Rate", 0.15, 1.2, Linear),
                ],
            ),
            ("Glass", &[(5, "Level", 0.0, 0.7, SlowStart)]),
        ],
        nodes: &[
            Plugin(
                TRIOSC_ID,
                &[
                    ("Osc 1 Level", 0.5),
                    ("Osc 2 Coarse", 0.0),
                    ("Osc 2 Fine (cents)", 7.0),
                    ("Osc 2 Level", 0.4),
                    ("Amp Sustain", 0.85),
                    ("Unison Voices", 5.0),
                    ("Unison Spread (cents)", 16.0),
                    ("Filter Envelope Amount", 6.0),
                    ("Level", 0.5),
                ],
                1.0,
            ),
            Transpose(12),
            Plugin(
                SYNTH_ID,
                &[
                    ("Wave", 2.0),
                    ("Sustain", 0.8),
                    ("Release", 2_400.0),
                    ("Gain", -20.0),
                ],
                1.0,
            ),
            Plugin(
                TINES_ID,
                &[("Bell", 0.7), ("Bark", 0.1), ("Release", 1_200.0)],
                1.0,
            ),
            Plugin(CHORUS_ID, &[("Spread", 0.9)], 1.0),
            Plugin(SHIMMER_ID, &[("Size", 0.85), ("Mix", 1.0)], 1.0),
        ],
        cables: &[
            (INPUT, 2, 0.0),
            (INPUT, 3, 0.0),
            (3, 4, 0.0),
            (3, 5, 0.0),
            (2, 6, 0.0),
            (4, 6, 0.0),
            (5, 6, -8.0),
            (6, OUTPUT, 0.0),
            (6, 7, 0.0),
            (7, OUTPUT, -5.0),
        ],
    },
];

/// The parameter list of a node, with the checks a preset's own values get.
struct NodeParams<'a> {
    processor: &'a str,
    list: Vec<ParamDescriptor>,
}

impl NodeParams<'_> {
    fn find(&self, name: &str, value: f64) -> Result<&ParamDescriptor, PresetError> {
        let param = self
            .list
            .iter()
            .find(|param| param.name == name)
            .ok_or_else(|| PresetError::UnknownParam {
                processor: self.processor.to_owned(),
                name: name.to_owned(),
            })?;
        if param.clamp(value) == value {
            Ok(param)
        } else {
            Err(PresetError::OutOfRange {
                processor: self.processor.to_owned(),
                name: name.to_owned(),
                value,
            })
        }
    }
}

fn node_params<'a>(processor: &'a str, registry: &Registry) -> Result<NodeParams<'a>, PresetError> {
    let instance = registry
        .get(&ProcessorId::new(processor))
        .ok_or_else(|| PresetError::UnknownProcessor(processor.to_owned()))?
        .create(&ProcessorState::default())
        .map_err(|error| PresetError::InvalidState {
            processor: processor.to_owned(),
            reason: error.to_string(),
        })?;
    Ok(NodeParams {
        processor,
        list: instance.controller.params().to_vec(),
    })
}

impl WovenPreset {
    fn takes_notes(&self, node: u32, registry: &Registry) -> bool {
        let index = (node as usize).checked_sub(OUTPUT as usize + 1);
        match index.and_then(|index| self.nodes.get(index)) {
            Some(Transpose(_)) => true,
            Some(Plugin(id, ..)) => registry
                .get(&ProcessorId::new(*id))
                .is_some_and(|factory| factory.info().kind == ProcessorKind::Instrument),
            None => false,
        }
    }

    fn chain(&self, registry: &Registry) -> Result<Chain, PresetError> {
        let refused = |error: ChainError| PresetError::InvalidState {
            processor: self.preset.processor.to_owned(),
            reason: format!("{}: {error}", self.preset.name),
        };
        let mut chain = Chain::empty();
        let mut params = Vec::with_capacity(self.nodes.len());
        for node in self.nodes {
            match node {
                Plugin(processor, values, mix) => {
                    let list = node_params(processor, registry)?;
                    let mut config = ProcessorConfig::new(ProcessorId::new(*processor));
                    for (name, value) in *values {
                        config.state.params.push(ParamValue {
                            id: list.find(name, *value)?.id,
                            value: *value,
                        });
                    }
                    let id = chain.add_plugin(config, FIRST_AT).map_err(refused)?;
                    chain.set_plugin(id, Some(*mix), None).map_err(refused)?;
                    params.push((id, Some(list)));
                }
                Transpose(semitones) => {
                    let id = chain.free_id();
                    let kind = NodeKind::Keys {
                        low: 0,
                        high: crate::config::MIDI_KEY_MAX,
                        transpose: *semitones,
                    };
                    chain.insert(id, kind, FIRST_AT).map_err(refused)?;
                    params.push((id, None));
                }
            }
        }
        for (from, to, gain) in self.cables {
            let port = if self.takes_notes(*to, registry) {
                Port::Notes
            } else {
                Port::Audio
            };
            chain
                .connect(
                    CableEnds::new(NodeId(*from), port, NodeId(*to), port),
                    *gain,
                )
                .map_err(refused)?;
        }
        for (knob, (name, links)) in self.macros.iter().enumerate() {
            chain.name_macro(knob, name).map_err(refused)?;
            for (node, param, from, to, curve) in *links {
                let node = NodeId(*node);
                let list = params
                    .iter()
                    .find(|(id, _)| *id == node)
                    .and_then(|(_, list)| list.as_ref())
                    .ok_or_else(|| refused(ChainError::NotAPlugin(node)))?;
                let min = list.find(param, *from)?.to_normalized(*from);
                let param = list.find(param, *to)?;
                chain
                    .link_macro(MacroLink {
                        knob: knob as u8,
                        node,
                        param: param.id,
                        min,
                        max: param.to_normalized(*to),
                        curve: *curve,
                    })
                    .map_err(refused)?;
            }
        }
        arrange(&mut chain).map_err(refused)?;
        Ok(chain)
    }
}

/// Puts every node in the column after the last one that feeds it.
fn arrange(chain: &mut Chain) -> Result<(), ChainError> {
    let mut columns: Vec<(NodeId, usize)> = Vec::new();
    for id in chain.order() {
        let column = chain
            .cables
            .iter()
            .filter(|cable| cable.ends.to == id)
            .filter_map(|cable| columns.iter().find(|(from, _)| *from == cable.ends.from))
            .map(|(_, column)| column + 1)
            .max()
            .unwrap_or(0);
        let row = columns.iter().filter(|(_, other)| *other == column).count();
        columns.push((id, column));
        chain.place(
            id,
            [
                FIRST_AT[0] + column as f32 * COLUMN_STEP,
                FIRST_AT[1] + row as f32 * ROW_STEP,
            ],
        )?;
    }
    Ok(())
}

/// The chain of a Weave factory preset, `None` for every other processor.
pub(super) fn chain_for(
    preset: &FactoryPreset,
    registry: &Registry,
) -> Result<Option<Chain>, PresetError> {
    WEAVE_PRESETS
        .iter()
        .find(|woven| woven.preset.folder == preset.folder && woven.preset.name == preset.name)
        .map(|woven| woven.chain(registry))
        .transpose()
}
