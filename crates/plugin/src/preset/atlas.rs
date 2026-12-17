//! Factory presets for Atlas: a rompler bank of bells, keys, choirs,
//! strings, flutes and plucks for jerk, plugg, pluggnb and rage. Every layer
//! plays an original built-in patch, so the bank needs no sample library.
//!
//! Layer envelope 0 is the patch's own, 1 the layer ADSR. Layer filter 1 is
//! low pass. Voice modes: 0 poly, 1 mono, 2 legato. Times are milliseconds.

use super::factory::FactoryPreset;
use crate::builtin::{ATLAS_ID, ATLAS_LAYERS, AtlasPatch, AtlasState};
use crate::state::StateBlob;

/// Folder of the Atlas factory presets.
const FOLDER: &str = "Instruments/Atlas";

/// Built-in patch names, as `ATLAS_BUILTIN_PATCHES` spells them.
const GLASS_KEYS: &str = "Glass Keys";
const SOFT_PAD: &str = "Soft Pad";
const ROUND_BASS: &str = "Round Bass";
const NYLON_PLUCK: &str = "Nylon Pluck";
const DRAWBAR_ORGAN: &str = "Drawbar Organ";
const MUSIC_BOX: &str = "Music Box";
const TINE_EP: &str = "Tine EP";
const TUBULAR_BELL: &str = "Tubular Bell";
const AIR_CHOIR: &str = "Air Choir";
const BREATH_FLUTE: &str = "Breath Flute";

/// An Atlas preset: its parameters and the built-in patch of each layer.
pub(super) struct AtlasFactoryPreset {
    /// Parameters, as for any factory preset.
    pub preset: FactoryPreset,
    /// Built-in patch per layer; `None` leaves the layer empty.
    pub layers: [Option<&'static str>; ATLAS_LAYERS],
}

const fn atlas(
    name: &'static str,
    layers: [Option<&'static str>; ATLAS_LAYERS],
    values: &'static [(&'static str, f64)],
) -> AtlasFactoryPreset {
    AtlasFactoryPreset {
        preset: FactoryPreset {
            processor: ATLAS_ID,
            folder: FOLDER,
            name,
            values,
            sample: None,
        },
        layers,
    }
}

/// The layer blob of an Atlas factory preset; empty (the default patch)
/// for a preset not in the table.
pub(super) fn layers_blob(preset: &FactoryPreset) -> StateBlob {
    ATLAS_PRESETS
        .iter()
        .find(|atlas| atlas.preset.folder == preset.folder && atlas.preset.name == preset.name)
        .map(|atlas| {
            AtlasState {
                layers: atlas.layers.map(|layer| {
                    layer.map(|name| AtlasPatch::Builtin {
                        name: name.to_owned(),
                    })
                }),
            }
            .to_blob()
        })
        .unwrap_or_default()
}

pub(super) const ATLAS_PRESETS: &[AtlasFactoryPreset] = &[
    // Bells.
    atlas(
        "Frost Music Box",
        [Some(MUSIC_BOX), None, None, None],
        &[
            ("Level", 0.6),
            ("Layer 1 Transpose", 12.0),
            ("Reverb Mix", 0.3),
            ("Reverb Size", 0.7),
            ("Reverb Decay", 3_500.0),
        ],
    ),
    atlas(
        "Vault Tubular",
        [Some(TUBULAR_BELL), Some(GLASS_KEYS), None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Volume", 0.8),
            ("Layer 2 Volume", 0.3),
            ("Layer 2 Transpose", 12.0),
            ("Reverb Mix", 0.25),
        ],
    ),
    atlas(
        "Ice Celeste",
        [Some(GLASS_KEYS), Some(MUSIC_BOX), None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Transpose", 12.0),
            ("Layer 1 Volume", 0.75),
            ("Layer 2 Transpose", 24.0),
            ("Layer 2 Volume", 0.3),
            ("Chorus Mix", 0.25),
            ("Reverb Mix", 0.25),
        ],
    ),
    atlas(
        "Toy Glock Echo",
        [Some(MUSIC_BOX), None, None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Transpose", 24.0),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 1.0),
            ("Layer 1 Decay", 600.0),
            ("Layer 1 Sustain", 0.0),
            ("Layer 1 Release", 300.0),
            ("Delay Mix", 0.25),
            ("Delay Time", 375.0),
            ("Delay Feedback", 0.45),
            ("Reverb Mix", 0.2),
        ],
    ),
    // Keys.
    atlas(
        "Velvet Tine EP",
        [Some(TINE_EP), None, None, None],
        &[
            ("Level", 0.6),
            ("Chorus Mix", 0.35),
            ("Chorus Rate", 0.6),
            ("Reverb Mix", 0.15),
        ],
    ),
    atlas(
        "Night Tine Stack",
        [Some(TINE_EP), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Volume", 0.8),
            ("Layer 2 Volume", 0.25),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 1_200.0),
            ("Chorus Mix", 0.3),
            ("Reverb Mix", 0.25),
        ],
    ),
    atlas(
        "Chapel Drawbars",
        [Some(DRAWBAR_ORGAN), None, None, None],
        &[
            ("Level", 0.45),
            ("Layer 1 Filter", 1.0),
            ("Layer 1 Cutoff", 3_000.0),
            ("Chorus Mix", 0.3),
            ("Reverb Mix", 0.35),
            ("Reverb Size", 0.8),
            ("Reverb Decay", 4_500.0),
        ],
    ),
    atlas(
        "Toy Upright",
        [Some(GLASS_KEYS), Some(NYLON_PLUCK), None, None],
        &[
            ("Level", 0.5),
            ("Layer 1 Volume", 0.7),
            ("Layer 2 Volume", 0.45),
            ("Layer 2 Transpose", 12.0),
            ("Reverb Mix", 0.2),
        ],
    ),
    // Choirs, strings and pads.
    atlas(
        "Cathedral Ahh",
        [Some(AIR_CHOIR), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.5),
            ("Layer 1 Volume", 0.85),
            ("Layer 2 Volume", 0.2),
            ("Layer 2 Transpose", 12.0),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 2_500.0),
            ("Chorus Mix", 0.3),
            ("Reverb Mix", 0.35),
            ("Reverb Size", 0.85),
            ("Reverb Decay", 5_000.0),
        ],
    ),
    atlas(
        "Ghost Choir",
        [Some(AIR_CHOIR), Some(AIR_CHOIR), None, None],
        &[
            ("Level", 0.45),
            ("Layer 1 Filter", 1.0),
            ("Layer 1 Cutoff", 1_800.0),
            ("Layer 2 Volume", 0.35),
            ("Layer 2 Transpose", 12.0),
            ("Layer 2 Tune", 8.0),
            ("Chorus Mix", 0.4),
            ("Reverb Mix", 0.45),
            ("Reverb Size", 0.9),
            ("Reverb Decay", 7_000.0),
        ],
    ),
    atlas(
        "Velour Strings",
        [Some(SOFT_PAD), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.45),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 280.0),
            ("Layer 1 Release", 700.0),
            ("Layer 1 Filter", 1.0),
            ("Layer 1 Cutoff", 3_200.0),
            ("Layer 1 Tune", -7.0),
            ("Layer 2 Envelope", 1.0),
            ("Layer 2 Attack", 280.0),
            ("Layer 2 Release", 700.0),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 3_200.0),
            ("Layer 2 Tune", 7.0),
            ("Layer 2 Volume", 0.6),
            ("Chorus Mix", 0.4),
            ("Reverb Mix", 0.3),
        ],
    ),
    atlas(
        "Haze Poly Saw",
        [Some(SOFT_PAD), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.45),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 8.0),
            ("Layer 1 Release", 400.0),
            ("Layer 1 Filter", 1.0),
            ("Layer 1 Cutoff", 5_000.0),
            ("Layer 1 Tune", -12.0),
            ("Layer 1 Pan", -0.3),
            ("Layer 2 Envelope", 1.0),
            ("Layer 2 Attack", 8.0),
            ("Layer 2 Release", 400.0),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 5_000.0),
            ("Layer 2 Tune", 12.0),
            ("Layer 2 Pan", 0.3),
            ("Layer 2 Volume", 0.7),
            ("Chorus Mix", 0.35),
            ("Reverb Mix", 0.3),
        ],
    ),
    // Plucks and stabs.
    atlas(
        "Pizz Section",
        [Some(NYLON_PLUCK), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 1.0),
            ("Layer 1 Decay", 220.0),
            ("Layer 1 Sustain", 0.0),
            ("Layer 1 Release", 120.0),
            ("Layer 2 Envelope", 1.0),
            ("Layer 2 Attack", 3.0),
            ("Layer 2 Decay", 160.0),
            ("Layer 2 Sustain", 0.0),
            ("Layer 2 Release", 100.0),
            ("Layer 2 Volume", 0.35),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 2_200.0),
            ("Reverb Mix", 0.25),
        ],
    ),
    atlas(
        "Poly Saw Stab",
        [Some(SOFT_PAD), Some(SOFT_PAD), None, None],
        &[
            ("Level", 0.5),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 2.0),
            ("Layer 1 Decay", 320.0),
            ("Layer 1 Sustain", 0.15),
            ("Layer 1 Release", 200.0),
            ("Layer 1 Filter", 1.0),
            ("Layer 1 Cutoff", 4_000.0),
            ("Layer 1 Tune", -10.0),
            ("Layer 2 Envelope", 1.0),
            ("Layer 2 Attack", 2.0),
            ("Layer 2 Decay", 320.0),
            ("Layer 2 Sustain", 0.15),
            ("Layer 2 Release", 200.0),
            ("Layer 2 Filter", 1.0),
            ("Layer 2 Cutoff", 4_000.0),
            ("Layer 2 Transpose", 12.0),
            ("Layer 2 Volume", 0.5),
            ("Delay Mix", 0.2),
            ("Delay Time", 250.0),
            ("Reverb Mix", 0.2),
        ],
    ),
    atlas(
        "Glass Pizz Pluck",
        [Some(GLASS_KEYS), Some(NYLON_PLUCK), None, None],
        &[
            ("Level", 0.55),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 1.0),
            ("Layer 1 Decay", 260.0),
            ("Layer 1 Sustain", 0.0),
            ("Layer 1 Release", 150.0),
            ("Layer 1 Transpose", 12.0),
            ("Layer 2 Volume", 0.5),
            ("Delay Mix", 0.2),
            ("Delay Time", 330.0),
            ("Reverb Mix", 0.2),
        ],
    ),
    atlas(
        "Choir Hit",
        [Some(AIR_CHOIR), Some(TUBULAR_BELL), None, None],
        &[
            ("Level", 0.5),
            ("Layer 1 Envelope", 1.0),
            ("Layer 1 Attack", 3.0),
            ("Layer 1 Decay", 450.0),
            ("Layer 1 Sustain", 0.0),
            ("Layer 1 Release", 300.0),
            ("Layer 2 Volume", 0.35),
            ("Layer 2 Transpose", -12.0),
            ("Reverb Mix", 0.35),
            ("Reverb Size", 0.85),
        ],
    ),
    // Leads.
    atlas(
        "Hollow Flute",
        [Some(BREATH_FLUTE), None, None, None],
        &[("Level", 0.6), ("Chorus Mix", 0.2), ("Reverb Mix", 0.25)],
    ),
    atlas(
        "Ocarina Glide",
        [Some(BREATH_FLUTE), None, None, None],
        &[
            ("Level", 0.6),
            ("Voice Mode", 2.0),
            ("Glide", 90.0),
            ("Layer 1 Transpose", 12.0),
            ("Delay Mix", 0.2),
            ("Delay Time", 375.0),
            ("Reverb Mix", 0.25),
        ],
    ),
    // Bass.
    atlas(
        "Rom Round Bass",
        [Some(ROUND_BASS), Some(TINE_EP), None, None],
        &[
            ("Level", 0.6),
            ("Voice Mode", 1.0),
            ("Glide", 40.0),
            ("Layer 2 Volume", 0.2),
            ("Layer 2 Transpose", 12.0),
            ("Reverb Mix", 0.0),
        ],
    ),
];
