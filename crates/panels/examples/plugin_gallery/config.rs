//! What the site's picture of each built-in shows: its preset, its tab, and
//! what plays while it is taken.

/// Rate the picture's song is rendered at.
pub const SAMPLE_RATE: u32 = 48_000;
/// Repaints per second of playback, about what an open editor gets.
pub const FRAME_RATE: u32 = 30;
/// Widest picture, in pixels.
pub const MAX_WIDTH: u32 = 1800;
/// Pixels per point an editor is drawn with, before a wide one is reduced.
pub const SCALE: f32 = 3.0;
/// Quality the WebP files are encoded with, 0 to 100.
pub const WEBP_QUALITY: &str = "78";
/// Seconds played before a picture unless a shot asks for more.
const SECONDS: f32 = 2.4;

pub const DRUM_LOOP: &str = "Loops/Break - 140 BPM.wav";
/// The first pads of the kit, from the lowest key up.
pub const PAD_SAMPLES: [&str; 16] = [
    "Drums/Kicks/Kick - Deep.wav",
    "Drums/Snares/Snare - Bright.wav",
    "Drums/Claps/Clap - Tight.wav",
    "Drums/Percussion/Rim - Wood.wav",
    "Drums/Kicks/Kick - Hard.wav",
    "Drums/Snares/Snare - Dry.wav",
    "Drums/Hats/Hat - Closed Tight.wav",
    "Drums/Hats/Hat - Open.wav",
    "Drums/Percussion/Tom - Low.wav",
    "Drums/Percussion/Tom - High.wav",
    "Drums/Percussion/Conga - Skin.wav",
    "Drums/Percussion/Shaker - Pocket.wav",
    "Drums/808/808 - Round [C1].wav",
    "Drums/Claps/Clap - Room.wav",
    "Drums/Cymbals/Crash - Wash.wav",
    "Drums/Cymbals/Ride - Bell.wav",
];

/// What plays: an instrument's own notes, or the sound an effect works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// A held minor chord.
    Chord,
    /// One held low note.
    Bass,
    /// One held note in the voice's range.
    Lead,
    /// A bar of drums, on the keys a kit answers to.
    Drums,
}

/// A file from the bundled packs loaded into the processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    Nothing,
    /// The sample a Sampler or Grain Cloud plays.
    Sample(&'static str),
    /// The loop a Loop Slicer cuts at its transients.
    Loop(&'static str),
    /// A sample on every pad.
    Pads,
}

#[derive(Debug, Clone, Copy)]
pub struct Shot {
    /// Id without its `openstudio.` prefix.
    pub id: &'static str,
    /// A factory preset's name. None keeps the defaults.
    pub preset: Option<&'static str>,
    pub tab: usize,
    pub part: Part,
    pub load: Load,
    /// Seconds played before the picture.
    pub seconds: f32,
    /// Parameters set over the preset, by name.
    pub set: &'static [(&'static str, f64)],
    /// Places of a chain's nodes by id, so the whole graph is in view
    /// without scrolling.
    pub places: &'static [(u32, [f32; 2])],
}

const fn shot(id: &'static str, preset: &'static str, part: Part) -> Shot {
    Shot {
        preset: Some(preset),
        ..plain(id, part)
    }
}

/// The defaults of `id`.
const fn plain(id: &'static str, part: Part) -> Shot {
    Shot {
        id,
        preset: None,
        tab: 0,
        part,
        load: Load::Nothing,
        seconds: SECONDS,
        set: &[],
        places: &[],
    }
}

use Part::{Bass, Chord, Drums, Lead};

pub const SHOTS: &[Shot] = &[
    // Instruments.
    shot("atlas", "Toy Glock Echo", Chord),
    shot("bellwood", "Tower Bell", Chord),
    shot("drawbar", "Late Set", Chord),
    shot("drums", "Trap Rattle Kit", Drums),
    Shot {
        set: &[("Scan Position", 0.35)],
        ..shot("filament", "Slow Vowel Pad", Chord)
    },
    shot("fm", "Electric Piano", Chord),
    Shot {
        load: Load::Sample("Instruments/Synth/Pluck - Glass [C4].wav"),
        ..shot("grain", "Glass Shimmer", Chord)
    },
    shot("hexfm", "Tine Piano", Chord),
    shot("kick", "Boom 808 Kick", Bass),
    Shot {
        load: Load::Pads,
        tab: 1,
        ..plain("pads", Drums)
    },
    shot("prism", "Wide Saw Pad", Chord),
    Shot {
        load: Load::Sample("Instruments/Synth/Lead - Soft [A3].wav"),
        ..shot("sampler", "Looped Pad", Chord)
    },
    Shot {
        load: Load::Loop(DRUM_LOOP),
        ..plain("slicer", Drums)
    },
    shot("stack", "Anthem Stack", Chord),
    Shot {
        tab: 1,
        ..shot("stepbass", "Midnight Acid", Bass)
    },
    shot("strand", "Concert Harp", Chord),
    shot("synth", "Warm Saw Pad", Chord),
    shot("thump", "Rage Blown 808", Bass),
    shot("tines", "Chorus Ballad", Chord),
    shot("triosc", "Fat Unison Lead", Chord),
    shot("vocoder", "Classic Robot", Chord),
    Shot {
        set: &[("Osc 1 Position", 0.3), ("Osc 2 Position", 0.7)],
        ..shot("wavetable", "Neon Supersaw", Chord)
    },
    Shot {
        places: &[
            (0, [8.0, 120.0]),
            (2, [140.0, 24.0]),
            (3, [140.0, 220.0]),
            (4, [292.0, 24.0]),
            (5, [292.0, 220.0]),
            (6, [386.0, 120.0]),
            (7, [500.0, 24.0]),
            (1, [500.0, 220.0]),
        ],
        ..shot("weave_synth", "Shimmer Pad", Chord)
    },
    Shot {
        tab: 1,
        ..shot("xenology", "Rage Wall Lead", Chord)
    },
    // Effects.
    plain("chorus", Chord),
    shot("compressor", "Punchy Drums", Drums),
    plain("convolver", Drums),
    plain("crusher", Chord),
    shot("deesser", "Bright Vocal Tamer", Drums),
    shot("delay", "Dub Tape", Chord),
    shot("descant", "Choir 4", Lead),
    shot("distortion", "Warm Tube", Chord),
    shot("doubler", "Wide Hook Stack", Lead),
    shot("ducker", "Pump 1-4", Chord),
    shot("dustdeck", "Broken VHS", Chord),
    shot("eq", "Telephone", Chord),
    plain("filter", Chord),
    plain("flanger", Chord),
    shot("floorline", "Rage 808 Grit", Bass),
    shot("formant", "Smaller Voice", Lead),
    Shot {
        set: &[("Threshold", -18.0)],
        ..plain("gate", Drums)
    },
    shot("grainhaze", "Plugg Shimmer Dust", Chord),
    shot("grit", "Drum Bus Grit", Drums),
    Shot {
        set: &[("Gain", 14.0)],
        ..plain("limiter", Drums)
    },
    shot("maximizer", "Club Punch", Drums),
    shot("multiband", "Over the Top", Drums),
    plain("phaser", Chord),
    shot("pitch_corrector", "Gentle Minor", Lead),
    shot("pitch_shifter", "Small Voice", Lead),
    shot("plate", "Long Bright Plate", Chord),
    shot("reverb", "Large Hall", Chord),
    shot("rider", "Steady Lead", Lead),
    shot("rotary", "Full Spin", Chord),
    Shot {
        tab: 3,
        ..shot("shift", "Plugg Triplet Gate", Chord)
    },
    shot("shimmer", "Octave Bloom", Chord),
    shot("slackline", "Scratch", Drums),
    shot("soft_clipper", "Drum Bus Clip", Drums),
    Shot {
        seconds: 11.5,
        ..plain("spectrum", Drums)
    },
    shot("spring", "Surf Drip", Chord),
    Shot {
        set: &[
            ("Low width", 0.3),
            ("High width", 1.6),
            ("Mono below", 90.0),
        ],
        ..plain("stereo", Chord)
    },
    shot("stutter", "Triplet stutter", Drums),
    shot("tape", "Hot Reel", Chord),
    shot("tideline", "Vocal Resonance Tamer", Chord),
    shot("transient", "Snappy Drums", Drums),
    shot("tremolo", "Wide Pan 1-4", Chord),
    shot("trisquash", "Beat Squash", Drums),
    plain("tuner", Lead),
    shot("undertow", "Drowned Memory", Chord),
    plain("visualizer", Chord),
    plain("waveshaper", Chord),
    Shot {
        places: &[
            (0, [8.0, 120.0]),
            (2, [131.0, 24.0]),
            (3, [254.0, 120.0]),
            (4, [377.0, 24.0]),
            (5, [160.0, 220.0]),
            (6, [340.0, 220.0]),
            (1, [500.0, 120.0]),
        ],
        ..shot("weave", "Parallel Drum Crush", Drums)
    },
];
