//! Drum Pads constants.

/// Pads in a kit.
pub const PAD_COUNT: usize = 16;
/// Most velocity layers per pad.
pub const MAX_PAD_LAYERS: usize = 4;
/// Version written into new blobs.
pub(super) const BLOB_VERSION: u32 = 1;
/// Voices that can sound at once.
pub(super) const VOICES: usize = 16;
/// Key of pad 1; pad n plays on this key + n - 1 by default.
pub(super) const FIRST_KEY: f64 = 36.0;
/// Choke group the hi-hat pads share by default.
pub(super) const HAT_GROUP: f64 = 1.0;
/// Pads that start in the hi-hat choke group.
pub(super) const HAT_PADS: [usize; 3] = [3, 4, 15];
/// Samples of the default kit, inside the bundled packs, one per pad.
pub(super) const DEFAULT_KIT: [&str; PAD_COUNT] = [
    "pack:/Drums/Kicks/Kick - Deep.wav",
    "pack:/Drums/Snares/Snare - Dry.wav",
    "pack:/Drums/Claps/Clap - Tight.wav",
    "pack:/Drums/Hats/Hat - Closed Tight.wav",
    "pack:/Drums/Hats/Hat - Open.wav",
    "pack:/Drums/Percussion/Tom - Low.wav",
    "pack:/Drums/Percussion/Tom - High.wav",
    "pack:/Drums/Cymbals/Crash - Wash.wav",
    "pack:/Drums/Cymbals/Ride - Bell.wav",
    "pack:/Drums/Percussion/Rim - Wood.wav",
    "pack:/Drums/Percussion/Shaker - Pocket.wav",
    "pack:/Drums/Percussion/Conga - Skin.wav",
    "pack:/Drums/Kicks/Kick - Hard.wav",
    "pack:/Drums/Snares/Snare - Bright.wav",
    "pack:/Drums/Claps/Clap - Room.wav",
    "pack:/Drums/Hats/Hat - Closed Soft.wav",
];
