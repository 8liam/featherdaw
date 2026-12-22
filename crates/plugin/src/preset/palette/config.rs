//! The palette tables: role, genres and brightness of every factory
//! instrument preset, and an insert chain recipe per role.

use super::types::Genre::{self, *};
use super::types::SoundRole::{self, *};
use super::types::{FxRecipe, FxStep, SoundTags};
use crate::builtin::{
    COMPRESSOR_ID, DELAY_ID, DISTORTION_ID, DUSTDECK_ID, EQ_ID, FLOORLINE_ID, GRAINHAZE_ID,
    REVERB_ID, SHIFT_ID, SOFT_CLIPPER_ID, TRISQUASH_ID, UNDERTOW_ID,
};

/// Weight of a genre match against a brightness match when ranking.
pub(super) const GENRE_WEIGHT: f32 = 2.0;
/// Weight of the genre at position n in a preset's list: the first counts
/// fully, later ones a little less.
pub(super) const GENRE_RANK_FALLOFF: f32 = 0.1;
/// Brightness wanted when the caller gives none.
pub(super) const NEUTRAL_BRIGHTNESS: f32 = 0.5;

/// GM keys a Drum Synth kit plays each part on.
const SNARE_KEY: u8 = 38;
const CLAP_KEY: u8 = 39;
const HAT_KEY: u8 = 42;
const OPEN_HAT_KEY: u8 = 46;
const RIM_KEY: u8 = 37;
const TOM_KEY: u8 = 45;
/// Key a Bass Drum preset sounds right on (C2).
const KICK_KEY: u8 = 36;

const CLUB: &[Genre] = &[House, Techno, Dnb];
const URBAN: &[Genre] = &[Trap, Drill, Rnb, Plugg, Jerk, Rage, UkJerk, Pluggnb];
const CHILL: &[Genre] = &[Lofi, Rnb, Ambient];
const WIDE: &[Genre] = &[Ambient, Cinematic, Pop];
const POP: &[Genre] = &[Pop, House, Rnb];
const PLUGG_BELL: &[Genre] = &[Ambient, Cinematic, Pop, Plugg, Pluggnb];

const fn tag(
    id: &'static str,
    role: SoundRole,
    genres: &'static [Genre],
    brightness: f32,
) -> SoundTags {
    SoundTags {
        id,
        role,
        genres,
        brightness,
        key: None,
    }
}

const fn keyed(
    id: &'static str,
    role: SoundRole,
    genres: &'static [Genre],
    brightness: f32,
    key: u8,
) -> SoundTags {
    SoundTags {
        id,
        role,
        genres,
        brightness,
        key: Some(key),
    }
}

/// One row per factory instrument preset.
pub(super) const TAGS: &[SoundTags] = &[
    // Synth.
    tag("Instruments/Synth/Warm Saw Pad", Pad, POP, 0.45),
    tag("Instruments/Synth/Pluck Lead", Pluck, POP, 0.7),
    tag("Instruments/Synth/Hollow Square", Lead, &[Pop, Lofi], 0.5),
    tag("Instruments/Synth/Sub Bass", SubBass, URBAN, 0.1),
    tag("Instruments/Synth/Reed Bass", Bass, &[House, Lofi], 0.35),
    tag("Instruments/Synth/Soft Keys", Keys, CHILL, 0.4),
    tag(
        "Instruments/Synth/Clean Sine Sub",
        SubBass,
        &[Trap, Drill, House, Dnb],
        0.05,
    ),
    tag(
        "Instruments/Synth/Long 808 Tail",
        SubBass,
        &[Trap, Drill, Rnb, Plugg, Pluggnb, Jerk, Rage],
        0.1,
    ),
    tag(
        "Instruments/Synth/Pluck Bass",
        Bass,
        &[House, Pop, Dnb],
        0.45,
    ),
    tag("Instruments/Synth/Velvet Pad", Pad, &[Rnb, Pop, Lofi], 0.35),
    tag("Instruments/Synth/Square Organ", Keys, &[House, Lofi], 0.5),
    tag(
        "Instruments/Synth/Bright Saw Lead",
        Lead,
        &[Pop, House, Dnb, Rage],
        0.85,
    ),
    tag(
        "Instruments/Synth/Square Chip Lead",
        Lead,
        &[Pop, Lofi],
        0.75,
    ),
    tag(
        "Instruments/Synth/Tick Saw Arp",
        Arp,
        &[Techno, House, Pop],
        0.6,
    ),
    // Tri Osc.
    tag(
        "Instruments/Tri Osc/Fat Unison Lead",
        Lead,
        &[Pop, House, Dnb, Rage],
        0.75,
    ),
    tag(
        "Instruments/Tri Osc/Sub Mono Bass",
        SubBass,
        &[House, Techno, Dnb],
        0.2,
    ),
    tag("Instruments/Tri Osc/Analog Pad", Pad, WIDE, 0.45),
    tag("Instruments/Tri Osc/Pluck Arp", Arp, CLUB, 0.55),
    tag("Instruments/Tri Osc/Acid Mono", Bass, &[Techno, House], 0.6),
    tag("Instruments/Tri Osc/Glass Bell", Bell, PLUGG_BELL, 0.8),
    tag(
        "Instruments/Tri Osc/Zap Pluck",
        Pluck,
        &[Trap, Rage, Jerk],
        0.75,
    ),
    tag(
        "Instruments/Tri Osc/Gliding 808",
        SubBass,
        &[Trap, Drill, UkJerk, Rage, Jerk],
        0.15,
    ),
    tag(
        "Instruments/Tri Osc/Round Triangle Sub",
        SubBass,
        &[House, Dnb, Pop],
        0.1,
    ),
    tag(
        "Instruments/Tri Osc/Reese Drift",
        Bass,
        &[Dnb, Techno, Drill],
        0.35,
    ),
    tag("Instruments/Tri Osc/Snarl Growl", Bass, &[Dnb, Trap], 0.55),
    tag(
        "Instruments/Tri Osc/Dusk Pad",
        Pad,
        &[Ambient, Cinematic, Techno],
        0.2,
    ),
    tag(
        "Instruments/Tri Osc/Air Veil Pad",
        Pad,
        &[Ambient, Pop, Cinematic],
        0.8,
    ),
    tag(
        "Instruments/Tri Osc/House Chord Pluck",
        Pluck,
        &[House, Pop],
        0.6,
    ),
    tag(
        "Instruments/Tri Osc/Lofi Felt Pluck",
        Pluck,
        &[Lofi, Rnb],
        0.35,
    ),
    tag(
        "Instruments/Tri Osc/Music Box",
        Bell,
        &[Lofi, Cinematic, Pop, Plugg],
        0.75,
    ),
    tag(
        "Instruments/Tri Osc/Soft Sine Lead",
        Lead,
        &[Rnb, Lofi, Ambient],
        0.35,
    ),
    tag(
        "Instruments/Tri Osc/Wide Super Lead",
        Lead,
        &[House, Pop, Dnb, Rage],
        0.85,
    ),
    tag(
        "Instruments/Tri Osc/Crystal Arp",
        Arp,
        &[Pop, Trap, House],
        0.7,
    ),
    tag(
        "Instruments/Tri Osc/Saw Chord Stab",
        Stab,
        &[House, Techno, Dnb],
        0.6,
    ),
    tag(
        "Instruments/Tri Osc/Slow Strings",
        Pad,
        &[Cinematic, Pop, Rnb],
        0.55,
    ),
    tag(
        "Instruments/Tri Osc/Noise Sweep Riser",
        Fx,
        &[House, Techno, Pop, Dnb, JerseyClub],
        0.7,
    ),
    // FM Synth.
    tag(
        "Instruments/FM Synth/Electric Piano",
        Keys,
        &[Rnb, Lofi, Pop, Pluggnb],
        0.5,
    ),
    tag("Instruments/FM Synth/Glass Bell", Bell, WIDE, 0.8),
    tag("Instruments/FM Synth/FM Bass", Bass, &[Pop, House], 0.45),
    tag(
        "Instruments/FM Synth/Metal Pluck",
        Pluck,
        &[Techno, Trap],
        0.75,
    ),
    tag(
        "Instruments/FM Synth/Brass Stab",
        Stab,
        &[Pop, Cinematic],
        0.6,
    ),
    tag(
        "Instruments/FM Synth/Soft Organ",
        Keys,
        &[Lofi, Rnb, House],
        0.4,
    ),
    tag(
        "Instruments/FM Synth/Mellow Tines",
        Keys,
        &[Rnb, Lofi, Pop, Pluggnb],
        0.4,
    ),
    tag("Instruments/FM Synth/Dusty Keys", Keys, &[Lofi, Rnb], 0.3),
    tag(
        "Instruments/FM Synth/Tubular Chime",
        Bell,
        &[Cinematic, Ambient],
        0.7,
    ),
    tag(
        "Instruments/FM Synth/Digital Blip Arp",
        Arp,
        &[Techno, Pop, Trap],
        0.75,
    ),
    tag(
        "Instruments/FM Synth/Bold Brass Hit",
        Stab,
        &[Cinematic, Pop, Trap],
        0.65,
    ),
    tag(
        "Instruments/FM Synth/Laser Drop",
        Fx,
        &[Dnb, Trap, Techno, Rage],
        0.6,
    ),
    // Hex FM.
    tag(
        "Instruments/Hex FM/Tine Piano",
        Keys,
        &[Rnb, Pop, Lofi],
        0.55,
    ),
    tag("Instruments/Hex FM/Crystal Bell", Bell, WIDE, 0.85),
    tag(
        "Instruments/Hex FM/Punch Bass",
        Bass,
        &[House, Pop, Techno],
        0.4,
    ),
    tag(
        "Instruments/Hex FM/Brass Section",
        Stab,
        &[Cinematic, Pop],
        0.6,
    ),
    tag(
        "Instruments/Hex FM/Breath Flute",
        Lead,
        &[Ambient, Cinematic, Lofi],
        0.45,
    ),
    tag(
        "Instruments/Hex FM/Clav Funk",
        Keys,
        &[Pop, House, Rnb],
        0.65,
    ),
    tag("Instruments/Hex FM/Deep Sub", SubBass, URBAN, 0.1),
    tag("Instruments/Hex FM/Drawbar Organ", Keys, &[House, Rnb], 0.5),
    tag(
        "Instruments/Hex FM/Evolving Pad",
        Pad,
        &[Ambient, Cinematic],
        0.5,
    ),
    tag(
        "Instruments/Hex FM/Feedback Lead",
        Lead,
        &[Techno, Dnb],
        0.8,
    ),
    keyed(
        "Instruments/Hex FM/Fixed Drum Hit",
        Perc,
        &[Techno, House],
        0.6,
        KICK_KEY,
    ),
    tag("Instruments/Hex FM/Harp Pluck", Pluck, WIDE, 0.6),
    tag(
        "Instruments/Hex FM/Metal Clang",
        Fx,
        &[Techno, Cinematic],
        0.8,
    ),
    tag(
        "Instruments/Hex FM/Ring Bell",
        Bell,
        &[Ambient, Techno],
        0.75,
    ),
    tag("Instruments/Hex FM/Saw Stack", Lead, &[Pop, House], 0.75),
    tag(
        "Instruments/Hex FM/Wood Marimba",
        Bell,
        &[Pop, Lofi, House],
        0.5,
    ),
    tag(
        "Instruments/Hex FM/Rubber Pluck Bass",
        Bass,
        &[House, Pop, Rnb],
        0.4,
    ),
    tag(
        "Instruments/Hex FM/Soft Glass Pad",
        Pad,
        &[Ambient, Rnb, Pop],
        0.6,
    ),
    tag(
        "Instruments/Hex FM/Bright Tine Keys",
        Keys,
        &[Pop, Rnb, House],
        0.65,
    ),
    tag(
        "Instruments/Hex FM/Vibe Mallet",
        Bell,
        &[Lofi, Rnb, Pop],
        0.55,
    ),
    tag(
        "Instruments/Hex FM/Horn Swell",
        Stab,
        &[Cinematic, Pop],
        0.5,
    ),
    tag(
        "Instruments/Hex FM/Metal Drone",
        Fx,
        &[Cinematic, Ambient, Techno],
        0.45,
    ),
    tag(
        "Instruments/Hex FM/Plugg FM Bell",
        Bell,
        &[Plugg, Pluggnb, Jerk],
        0.75,
    ),
    tag(
        "Instruments/Hex FM/Crystal Box FM",
        Bell,
        &[Plugg, Rage, Jerk],
        0.85,
    ),
    tag(
        "Instruments/Hex FM/Retro Game Lead",
        Lead,
        &[Plugg, Rage, Jerk],
        0.7,
    ),
    tag(
        "Instruments/Hex FM/Jerk Glass EP",
        Keys,
        &[Jerk, Pluggnb, Plugg],
        0.6,
    ),
    tag(
        "Instruments/Hex FM/Zap FM Pluck",
        Pluck,
        &[Rage, Plugg, Jerk],
        0.7,
    ),
    tag(
        "Instruments/Hex FM/Rubber FM Bass",
        Bass,
        &[Plugg, Jerk, Rage],
        0.3,
    ),
    // Weave Synth.
    tag("Instruments/Weave Synth/Shimmer Pad", Pad, WIDE, 0.55),
    // Strand.
    tag(
        "Instruments/Strand/Nylon Pluck",
        Pluck,
        &[Lofi, Pop, Rnb],
        0.45,
    ),
    tag(
        "Instruments/Strand/Steel Pluck",
        Pluck,
        &[Pop, Cinematic],
        0.7,
    ),
    tag("Instruments/Strand/Concert Harp", Pluck, WIDE, 0.6),
    tag(
        "Instruments/Strand/Muted Pluck",
        Pluck,
        &[House, Lofi],
        0.35,
    ),
    tag("Instruments/Strand/Bright Bow", Pad, &[Cinematic, Pop], 0.7),
    tag(
        "Instruments/Strand/Bright Zither",
        Pluck,
        &[Cinematic, Ambient],
        0.75,
    ),
    tag(
        "Instruments/Strand/Glass Harp",
        Bell,
        &[Ambient, Cinematic],
        0.75,
    ),
    tag(
        "Instruments/Strand/Low Cello Bow",
        Pad,
        &[Cinematic, Ambient],
        0.3,
    ),
    tag(
        "Instruments/Strand/Round Bass",
        Bass,
        &[Lofi, Rnb, Pop],
        0.3,
    ),
    tag(
        "Instruments/Strand/Slow Bow",
        Pad,
        &[Cinematic, Ambient],
        0.45,
    ),
    tag("Instruments/Strand/Upright Thumb", Bass, &[Lofi, Rnb], 0.25),
    tag(
        "Instruments/Strand/Silk Bow Pad",
        Pad,
        &[Ambient, Cinematic, Rnb],
        0.4,
    ),
    tag(
        "Instruments/Strand/Kalimba Tine",
        Pluck,
        &[Lofi, Pop, Ambient],
        0.55,
    ),
    tag(
        "Instruments/Strand/Ensemble Bow",
        Pad,
        &[Cinematic, Pop],
        0.55,
    ),
    // Step Bass.
    tag(
        "Instruments/Step Bass/Squelch Line",
        Bass,
        &[Techno, House],
        0.6,
    ),
    tag(
        "Instruments/Step Bass/Rubber Bass",
        Bass,
        &[House, Techno],
        0.35,
    ),
    tag("Instruments/Step Bass/Midnight Acid", Bass, &[Techno], 0.5),
    tag(
        "Instruments/Step Bass/Octave Bounce",
        Bass,
        &[House, Pop],
        0.5,
    ),
    tag(
        "Instruments/Step Bass/Plain Mono",
        Bass,
        &[House, Techno],
        0.4,
    ),
    tag(
        "Instruments/Step Bass/Slide Groove",
        Bass,
        &[Techno, House],
        0.5,
    ),
    tag(
        "Instruments/Step Bass/Square Walk",
        Bass,
        &[House, Lofi],
        0.4,
    ),
    tag(
        "Instruments/Step Bass/Triplet Run",
        Bass,
        &[Techno, Dnb],
        0.55,
    ),
    tag(
        "Instruments/Step Bass/Deep House Mono",
        Bass,
        &[House, Rnb],
        0.3,
    ),
    tag(
        "Instruments/Step Bass/Rumble Saw",
        Bass,
        &[Techno, Dnb],
        0.2,
    ),
    // Tines.
    tag("Instruments/Tines/Suitcase", Keys, &[Rnb, Lofi, Pop], 0.45),
    tag(
        "Instruments/Tines/Stage Bark",
        Keys,
        &[Rnb, Pop, House],
        0.65,
    ),
    tag(
        "Instruments/Tines/Soft Tonebar",
        Keys,
        &[Rnb, Lofi, Ambient],
        0.25,
    ),
    tag(
        "Instruments/Tines/Bell Keys",
        Keys,
        &[Pop, Rnb, Pluggnb],
        0.75,
    ),
    tag("Instruments/Tines/Dusty Keys", Keys, &[Lofi, Rnb], 0.2),
    tag(
        "Instruments/Tines/Chorus Ballad",
        Keys,
        &[Rnb, Pop, Ambient],
        0.45,
    ),
    tag("Instruments/Tines/Fast Pan", Keys, &[Rnb, House, Pop], 0.5),
    tag(
        "Instruments/Tines/Plugg Glass Keys",
        Keys,
        &[Plugg, Pluggnb, Rnb],
        0.7,
    ),
    // Filament.
    tag(
        "Instruments/Filament/Slow Vowel Pad",
        Pad,
        &[Ambient, Cinematic, Rnb],
        0.4,
    ),
    tag(
        "Instruments/Filament/Frozen Choir",
        Pad,
        &[Cinematic, Ambient, Trap],
        0.5,
    ),
    tag(
        "Instruments/Filament/Glassy Keys",
        Keys,
        &[Pop, Rnb, Ambient],
        0.75,
    ),
    tag(
        "Instruments/Filament/Basalt Growl",
        Bass,
        &[Dnb, Techno, Drill],
        0.5,
    ),
    tag(
        "Instruments/Filament/Assembly Line Voice",
        Lead,
        &[House, Techno, Pop],
        0.6,
    ),
    tag(
        "Instruments/Filament/Slow Weather",
        Pad,
        &[Ambient, Cinematic],
        0.45,
    ),
    tag(
        "Instruments/Filament/Foundry Bell",
        Bell,
        &[Cinematic, Ambient, Trap],
        0.6,
    ),
    tag(
        "Instruments/Filament/Ridge Wind",
        Fx,
        &[Ambient, Cinematic],
        0.5,
    ),
    tag(
        "Instruments/Filament/Melted Lead",
        Lead,
        &[Lofi, Rnb, Pop],
        0.45,
    ),
    tag(
        "Instruments/Filament/Held Breath",
        Pad,
        &[Ambient, Cinematic, Lofi],
        0.55,
    ),
    // Bellwood.
    tag(
        "Instruments/Bellwood/Rosewood",
        Bell,
        &[Pop, House, Rnb],
        0.45,
    ),
    tag(
        "Instruments/Bellwood/Soft Yarn",
        Bell,
        &[Lofi, Ambient, Rnb],
        0.2,
    ),
    tag(
        "Instruments/Bellwood/Motor Vibes",
        Bell,
        &[Rnb, Lofi, Cinematic],
        0.4,
    ),
    tag("Instruments/Bellwood/Log Drum", Bass, &[House, Pop], 0.35),
    tag(
        "Instruments/Bellwood/Glock Sparkle",
        Bell,
        &[Pop, Cinematic, Trap],
        0.9,
    ),
    tag(
        "Instruments/Bellwood/Tower Bell",
        Bell,
        &[Cinematic, Ambient, Drill],
        0.6,
    ),
    tag(
        "Instruments/Bellwood/Thumb Piano",
        Pluck,
        &[Lofi, Pop, House],
        0.55,
    ),
    tag(
        "Instruments/Bellwood/Glass Bowl",
        Pad,
        &[Ambient, Cinematic],
        0.5,
    ),
    tag(
        "Instruments/Bellwood/Plugg Bells",
        Bell,
        &[Plugg, Pluggnb, Trap],
        0.75,
    ),
    tag(
        "Instruments/Bellwood/Dusty Kalimba",
        Pluck,
        &[Lofi, Rnb],
        0.25,
    ),
    // Drawbar.
    tag(
        "Instruments/Drawbar/Front Room",
        Keys,
        &[Rnb, Lofi, House],
        0.4,
    ),
    tag(
        "Instruments/Drawbar/Sunday Shout",
        Keys,
        &[Rnb, Pop, House],
        0.7,
    ),
    tag("Instruments/Drawbar/Late Set", Keys, &[Lofi, Rnb], 0.45),
    tag("Instruments/Drawbar/Crunch Riff", Keys, &[Pop, Rage], 0.75),
    tag(
        "Instruments/Drawbar/Quiet Flute",
        Keys,
        &[Ambient, Lofi, Cinematic],
        0.25,
    ),
    tag(
        "Instruments/Drawbar/Wide Open",
        Keys,
        &[Pop, House, Cinematic],
        0.8,
    ),
    tag(
        "Instruments/Drawbar/Mellow Bed",
        Pad,
        &[Rnb, Lofi, Ambient],
        0.2,
    ),
    tag(
        "Instruments/Drawbar/Percussive Funk",
        Keys,
        &[House, Rnb, Pop],
        0.6,
    ),
    tag(
        "Instruments/Drawbar/Reed Nasal",
        Keys,
        &[Lofi, Cinematic],
        0.55,
    ),
    tag("Instruments/Drawbar/Whistle Top", Keys, &[House, Pop], 0.85),
    // Thump.
    tag(
        "Instruments/Thump/Plugg Late Thump",
        Bass,
        &[Plugg, Pluggnb, Trap],
        0.45,
    ),
    tag(
        "Instruments/Thump/Jerk Deep Sub",
        SubBass,
        &[Jerk, UkJerk],
        0.05,
    ),
    tag("Instruments/Thump/Rage Grit 808", Bass, &[Rage, Trap], 0.6),
    tag(
        "Instruments/Thump/Long Glide 808",
        SubBass,
        &[Trap, Rage, Plugg],
        0.2,
    ),
    // Xenology.
    tag(
        "Instruments/Xenology/Glass Stair Bell",
        Bell,
        &[Trap, Plugg, Pluggnb],
        0.75,
    ),
    tag(
        "Instruments/Xenology/Candy Tine Keys",
        Keys,
        &[Pluggnb, Rnb, Plugg],
        0.55,
    ),
    tag(
        "Instruments/Xenology/Velvet Night Organ",
        Keys,
        &[Rnb, Pluggnb],
        0.45,
    ),
    tag(
        "Instruments/Xenology/Hazy Choir Pad",
        Pad,
        &[Pluggnb, Rnb, Ambient],
        0.35,
    ),
    tag(
        "Instruments/Xenology/Satin String Pad",
        Pad,
        &[Rnb, Trap, Cinematic],
        0.45,
    ),
    tag(
        "Instruments/Xenology/Hollow Brass Stab",
        Stab,
        &[Trap, Drill],
        0.5,
    ),
    tag(
        "Instruments/Xenology/Skip Pluck",
        Pluck,
        &[Jerk, UkJerk, Plugg],
        0.65,
    ),
    tag(
        "Instruments/Xenology/Jerk Velvet Sub",
        SubBass,
        &[Jerk, UkJerk, Plugg],
        0.05,
    ),
    tag(
        "Instruments/Xenology/Rubber Finger Bass",
        Bass,
        &[Plugg, Jerk, Rnb],
        0.3,
    ),
    tag(
        "Instruments/Xenology/Rage Wall Lead",
        Lead,
        &[Rage, Trap],
        0.85,
    ),
    tag("Instruments/Xenology/Rage Sync Scream", Lead, &[Rage], 0.9),
    tag(
        "Instruments/Xenology/Bit Siren Lead",
        Lead,
        &[Rage, Jerk],
        0.8,
    ),
    tag(
        "Instruments/Xenology/Plugg Soft Saw",
        Lead,
        &[Plugg, Pluggnb],
        0.4,
    ),
    tag(
        "Instruments/Xenology/Plugg Music Box",
        Bell,
        &[Plugg, Pluggnb, Trap],
        0.8,
    ),
    tag(
        "Instruments/Xenology/Dream Bell Echo",
        Bell,
        &[Pluggnb, Plugg, Rnb],
        0.6,
    ),
    tag(
        "Instruments/Xenology/Late Night Tine",
        Keys,
        &[Rnb, Pluggnb],
        0.35,
    ),
    tag(
        "Instruments/Xenology/Ring Mod Chime",
        Bell,
        &[Trap, Plugg, Rage],
        0.7,
    ),
    tag(
        "Instruments/Xenology/Cross FM Growl",
        Bass,
        &[Rage, Trap],
        0.6,
    ),
    tag(
        "Instruments/Xenology/Phase Shift Pad",
        Pad,
        &[Trap, Rnb],
        0.5,
    ),
    tag(
        "Instruments/Xenology/Flanged Air Pad",
        Pad,
        &[Pluggnb, Ambient, Rnb],
        0.6,
    ),
    tag(
        "Instruments/Xenology/Dusty Tape Keys",
        Keys,
        &[Plugg, Rnb, Lofi],
        0.3,
    ),
    tag(
        "Instruments/Xenology/Split Bass Keys",
        Keys,
        &[Pluggnb, Rnb],
        0.4,
    ),
    tag(
        "Instruments/Xenology/Velocity Brass Layers",
        Stab,
        &[Trap, Rage],
        0.6,
    ),
    tag(
        "Instruments/Xenology/Ping Pong Pluck",
        Arp,
        &[Jerk, Rage, Plugg],
        0.6,
    ),
    tag(
        "Instruments/Xenology/Sample Hold Zap",
        Arp,
        &[Rage, Jerk],
        0.75,
    ),
    tag(
        "Instruments/Xenology/Macro Sweep Pad",
        Pad,
        &[Trap, Rage, Pluggnb],
        0.5,
    ),
    tag("Instruments/Xenology/Noise Riser", Fx, &[Trap, Rage], 0.7),
    tag(
        "Instruments/Xenology/Four Partial Stack",
        Lead,
        &[Pluggnb, Plugg, Rnb],
        0.55,
    ),
    // Wavetable.
    tag(
        "Instruments/Wavetable/Neon Supersaw",
        Lead,
        &[Trap, Rage, Pop],
        0.8,
    ),
    tag(
        "Instruments/Wavetable/Choir Drift Pad",
        Pad,
        &[Ambient, Rnb, Cinematic],
        0.4,
    ),
    tag(
        "Instruments/Wavetable/PWM Pluck",
        Pluck,
        &[Pop, House, Plugg],
        0.6,
    ),
    tag(
        "Instruments/Wavetable/Sync Sweep Lead",
        Lead,
        &[Rage, Techno],
        0.8,
    ),
    tag(
        "Instruments/Wavetable/Fold Growl Bass",
        Bass,
        &[Dnb, Techno, Rage],
        0.6,
    ),
    tag(
        "Instruments/Wavetable/Velvet Sub",
        SubBass,
        &[Trap, Jerk, Drill],
        0.05,
    ),
    tag(
        "Instruments/Wavetable/Drawbar Keys",
        Keys,
        &[Rnb, House],
        0.5,
    ),
    tag(
        "Instruments/Wavetable/Bit Step Arp",
        Arp,
        &[Rage, Plugg, Techno],
        0.7,
    ),
    tag(
        "Instruments/Wavetable/Glass Harmonic Bell",
        Bell,
        &[Plugg, Pluggnb, Trap],
        0.75,
    ),
    tag(
        "Instruments/Wavetable/Comb Phase Pad",
        Pad,
        &[Ambient, Lofi],
        0.45,
    ),
    tag(
        "Instruments/Wavetable/Noise Lift",
        Fx,
        &[House, Techno, Trap],
        0.7,
    ),
    tag(
        "Instruments/Wavetable/Gated Vox Stab",
        Stab,
        &[House, Pop],
        0.6,
    ),
    tag(
        "Instruments/Wavetable/Tidal Reese Bass",
        Bass,
        &[Dnb, Drill, Techno],
        0.35,
    ),
    tag(
        "Instruments/Wavetable/Talkback Vowel Lead",
        Lead,
        &[Pop, Rage, House],
        0.6,
    ),
    tag(
        "Instruments/Wavetable/Longwave 808",
        SubBass,
        &[Trap, Drill, Jerk],
        0.15,
    ),
    tag(
        "Instruments/Wavetable/Rust Jaw Growl",
        Bass,
        &[Dnb, Rage],
        0.55,
    ),
    tag(
        "Instruments/Wavetable/Paper Lantern Keys",
        Keys,
        &[Lofi, Rnb, Pluggnb],
        0.4,
    ),
    tag(
        "Instruments/Wavetable/Razor Sync Lead",
        Lead,
        &[Techno, Rage],
        0.85,
    ),
    // Bass Drum.
    keyed(
        "Instruments/Bass Drum/Classic 808",
        Kick,
        URBAN,
        0.2,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Punchy Kick",
        Kick,
        &[House, Pop, Dnb, JerseyClub],
        0.5,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Deep Sub",
        Kick,
        &[Trap, Ambient],
        0.15,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Hard Techno",
        Kick,
        &[Techno],
        0.6,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Short Thump",
        Kick,
        &[Lofi, Pop, Rnb],
        0.35,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Dirty Boom",
        Kick,
        &[Trap, Drill, Techno, Rage, UkJerk],
        0.45,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/House Punch",
        Kick,
        &[House, Pop, JerseyClub],
        0.5,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Boom 808 Kick",
        Kick,
        &[Trap, Drill, Rnb],
        0.2,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Tight Techno Kick",
        Kick,
        &[Techno, Dnb],
        0.65,
        KICK_KEY,
    ),
    keyed(
        "Instruments/Bass Drum/Soft Lofi Kick",
        Kick,
        &[Lofi, Rnb, Ambient],
        0.25,
        KICK_KEY,
    ),
    // Drum Synth kits, by the part each one is tuned for.
    keyed(
        "Instruments/Drum Synth/Standard Kit",
        Snare,
        &[Pop, House, Rnb],
        0.5,
        SNARE_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Tight Kit",
        Hat,
        &[Techno, House, Dnb],
        0.6,
        HAT_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Open Kit",
        Hat,
        &[House, Pop],
        0.6,
        OPEN_HAT_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Bright Kit",
        Clap,
        &[Pop, House, Trap, Jerk, JerseyClub, Pluggnb],
        0.75,
        CLAP_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Dark Kit",
        Perc,
        &[Lofi, Techno],
        0.3,
        TOM_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Wide Room",
        Perc,
        &[Cinematic, Pop],
        0.5,
        RIM_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Crisp Snare Kit",
        Snare,
        &[Trap, Dnb, Pop, Jerk, UkJerk, Rage, Plugg],
        0.7,
        SNARE_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Room Clap Kit",
        Clap,
        &[House, Pop, Rnb],
        0.6,
        CLAP_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Tick Hat Kit",
        Hat,
        &[Trap, Drill, Techno, Plugg, Rage, Jerk, UkJerk],
        0.85,
        HAT_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Dusty Lofi Kit",
        Snare,
        &[Lofi, Rnb],
        0.3,
        SNARE_KEY,
    ),
    keyed(
        "Instruments/Drum Synth/Trap Rattle Kit",
        Hat,
        &[Trap, Drill],
        0.7,
        HAT_KEY,
    ),
    // Sampler.
    tag("Instruments/Sampler/Glass Pluck", Pluck, &[Pop, Lofi], 0.7),
    tag("Instruments/Sampler/Pulse Bass", Bass, &[House, Pop], 0.45),
    tag("Instruments/Sampler/Sub Bass", SubBass, URBAN, 0.1),
    tag(
        "Instruments/Sampler/808 Round",
        SubBass,
        &[Trap, Drill],
        0.15,
    ),
    tag(
        "Instruments/Sampler/Reverse Glass",
        Fx,
        &[Ambient, Pop],
        0.65,
    ),
    tag(
        "Instruments/Sampler/Looped Pad",
        Pad,
        &[Ambient, Lofi],
        0.45,
    ),
    tag("Instruments/Sampler/Soft Lead", Lead, &[Pop, Lofi], 0.5),
    // Prism.
    tag("Instruments/Prism/Comb Pluck", Pluck, &[Techno, Pop], 0.6),
    tag("Instruments/Prism/Detuned Growl", Bass, &[Dnb, Trap], 0.6),
    tag("Instruments/Prism/Digital Pluck", Pluck, &[Pop, House], 0.7),
    tag(
        "Instruments/Prism/Zap Supersaw",
        Pluck,
        &[Trap, Rage, Jerk],
        0.8,
    ),
    tag("Instruments/Prism/FM Bite", Bass, &[Dnb, Techno], 0.65),
    tag("Instruments/Prism/Folded Lead", Lead, &[Techno, Dnb], 0.75),
    tag(
        "Instruments/Prism/Formant Choir",
        Pad,
        &[Cinematic, Ambient],
        0.5,
    ),
    tag(
        "Instruments/Prism/Gated Ladder",
        Arp,
        &[Techno, House],
        0.55,
    ),
    tag("Instruments/Prism/Glass Keys", Keys, &[Pop, Rnb], 0.7),
    tag("Instruments/Prism/Mirror Keys", Keys, &[Pop, Ambient], 0.6),
    tag(
        "Instruments/Prism/Noise Sweep",
        Fx,
        &[House, Techno, Pop],
        0.7,
    ),
    tag(
        "Instruments/Prism/Odd Even Organ",
        Keys,
        &[House, Rnb],
        0.55,
    ),
    tag(
        "Instruments/Prism/Prime Bell",
        Bell,
        &[Ambient, Cinematic],
        0.8,
    ),
    tag("Instruments/Prism/Pulse Bass", Bass, &[House, Pop], 0.45),
    tag(
        "Instruments/Prism/Round Sub Bass",
        SubBass,
        &[Trap, House, Dnb],
        0.1,
    ),
    tag("Instruments/Prism/Sync Scream", Lead, &[Dnb, Techno], 0.9),
    tag("Instruments/Prism/Vowel Lead", Lead, &[Pop, House], 0.6),
    tag(
        "Instruments/Prism/Wide Saw Pad",
        Pad,
        &[Pop, House, Cinematic],
        0.6,
    ),
    tag(
        "Instruments/Prism/Plugg PWM Bass",
        Bass,
        &[Plugg, Pluggnb, Rage],
        0.3,
    ),
    tag(
        "Instruments/Prism/Dusk Detune Pad",
        Pad,
        &[Rage, Jerk, Plugg],
        0.3,
    ),
    tag(
        "Instruments/Prism/Jerk Vowel Lead",
        Lead,
        &[Jerk, Plugg, Rage],
        0.55,
    ),
    tag(
        "Instruments/Prism/Lilac Wave Keys",
        Keys,
        &[Pluggnb, Plugg, Rage],
        0.5,
    ),
    // Prism bass, pads and FX.
    tag(
        "Instruments/Prism/Midnight Reese",
        Bass,
        &[Drill, Trap, Rage],
        0.35,
    ),
    tag(
        "Instruments/Prism/Gravel Growl",
        Bass,
        &[Trap, Rage, Drill],
        0.5,
    ),
    tag(
        "Instruments/Prism/Scanline Bass",
        Bass,
        &[Trap, Rage, Jerk],
        0.45,
    ),
    tag(
        "Instruments/Prism/Warp Grit Bass",
        Bass,
        &[Rage, Trap, Jerk],
        0.55,
    ),
    tag(
        "Instruments/Prism/Pressure Sub",
        SubBass,
        &[Trap, Drill, Jerk],
        0.15,
    ),
    tag(
        "Instruments/Prism/Slide Sub Drill",
        SubBass,
        &[Drill, UkJerk, Trap],
        0.2,
    ),
    tag(
        "Instruments/Prism/Wobble Pulse Bass",
        Bass,
        &[Trap, Jerk, Rage],
        0.35,
    ),
    tag(
        "Instruments/Prism/Ashen Pad",
        Pad,
        &[Trap, Drill, Cinematic],
        0.25,
    ),
    tag(
        "Instruments/Prism/Throat Choir Pad",
        Pad,
        &[Drill, Trap, Rage],
        0.4,
    ),
    tag(
        "Instruments/Prism/Cold Cathedral Drone",
        Pad,
        &[Cinematic, Drill, Trap],
        0.2,
    ),
    tag(
        "Instruments/Prism/Tremor Pulse Pad",
        Pad,
        &[Rage, Jerk, Trap],
        0.4,
    ),
    tag(
        "Instruments/Prism/Smog Atmosphere",
        Fx,
        &[Trap, Drill, Ambient],
        0.35,
    ),
    tag(
        "Instruments/Prism/Skyline Riser",
        Fx,
        &[Trap, Rage, Drill],
        0.75,
    ),
    tag(
        "Instruments/Prism/Floor Drop Impact",
        Fx,
        &[Trap, Drill, Rage],
        0.3,
    ),
    tag(
        "Instruments/Prism/Shard Glitch",
        Fx,
        &[Rage, Jerk, Trap],
        0.8,
    ),
    // Prism rage (`prism_rage.rs`).
    tag(
        "Instruments/Prism/Neon Riot Supersaw",
        Lead,
        &[Rage, Trap, Jerk],
        0.85,
    ),
    tag(
        "Instruments/Prism/Hyper Smear Lead",
        Lead,
        &[Rage, Trap, Plugg],
        0.75,
    ),
    tag(
        "Instruments/Prism/Scorch Glide Lead",
        Lead,
        &[Rage, Trap, Jerk],
        0.7,
    ),
    tag(
        "Instruments/Prism/Tar Slide Lead",
        Lead,
        &[Rage, Trap, Plugg],
        0.45,
    ),
    tag(
        "Instruments/Prism/Frost Spire Bell Lead",
        Lead,
        &[Rage, Plugg, Trap],
        0.8,
    ),
    tag(
        "Instruments/Prism/Shard Saw Pluck",
        Pluck,
        &[Rage, Trap, Jerk],
        0.75,
    ),
    tag(
        "Instruments/Prism/Laser Tick Pluck",
        Pluck,
        &[Rage, Jerk, Trap],
        0.8,
    ),
    tag(
        "Instruments/Prism/Gate Bait Chords",
        Stab,
        &[Rage, Trap, Jerk],
        0.7,
    ),
    tag(
        "Instruments/Prism/Sixteenth Gate Stack",
        Arp,
        &[Rage, Trap, Jerk],
        0.65,
    ),
    tag(
        "Instruments/Prism/Bent Halo Stab",
        Stab,
        &[Rage, Trap, Jerk],
        0.6,
    ),
    tag(
        "Instruments/Prism/Dive Hook Stab",
        Stab,
        &[Rage, Trap, Drill],
        0.55,
    ),
    tag(
        "Instruments/Prism/Opal Glass Bell",
        Pluck,
        &[Rage, Plugg, Trap],
        0.85,
    ),
    tag(
        "Instruments/Prism/Crimson Buzz Lead",
        Lead,
        &[Rage, Trap, Drill],
        0.35,
    ),
    tag(
        "Instruments/Prism/Grave Hum Synth",
        Lead,
        &[Rage, Trap, Drill],
        0.25,
    ),
    tag(
        "Instruments/Prism/Fever Saw Arp",
        Arp,
        &[Rage, Trap, Jerk],
        0.6,
    ),
    // Prism jerk, plugg and pluggnb.
    tag(
        "Instruments/Prism/Halo Sine Lead",
        Lead,
        &[Jerk, Plugg, Pluggnb],
        0.4,
    ),
    tag(
        "Instruments/Prism/Cartridge Square Lead",
        Lead,
        &[Jerk, Plugg, Pluggnb, Rage],
        0.7,
    ),
    tag(
        "Instruments/Prism/Hollow Reed Flute",
        Lead,
        &[Plugg, Pluggnb, Jerk],
        0.45,
    ),
    tag(
        "Instruments/Prism/Kettle Whistle",
        Lead,
        &[Plugg, Jerk, Pluggnb],
        0.75,
    ),
    tag(
        "Instruments/Prism/Chant Vowel Lead",
        Lead,
        &[Jerk, Pluggnb, Plugg],
        0.8,
    ),
    tag(
        "Instruments/Prism/Tin Music Box",
        Bell,
        &[Jerk, Plugg, Pluggnb],
        0.85,
    ),
    tag(
        "Instruments/Prism/Snow Globe Bell",
        Bell,
        &[Plugg, Pluggnb, Jerk],
        0.75,
    ),
    tag(
        "Instruments/Prism/Sugar Glass Pluck",
        Pluck,
        &[Jerk, Plugg, Pluggnb],
        0.7,
    ),
    tag(
        "Instruments/Prism/Pixel Stair Arp",
        Arp,
        &[Jerk, Plugg, Pluggnb, Rage],
        0.75,
    ),
    tag(
        "Instruments/Prism/Bitcrumb Arp",
        Arp,
        &[Jerk, Plugg, Pluggnb],
        0.65,
    ),
    tag(
        "Instruments/Prism/Nimbus Detune Pad",
        Pad,
        &[Pluggnb, Jerk, Plugg],
        0.45,
    ),
    tag(
        "Instruments/Prism/Lavender Air Pad",
        Pad,
        &[Pluggnb, Plugg, Jerk],
        0.55,
    ),
    tag(
        "Instruments/Prism/Velvet Dream Keys",
        Keys,
        &[Pluggnb, Plugg, Jerk],
        0.55,
    ),
    tag(
        "Instruments/Prism/Satin Tine Keys",
        Keys,
        &[Pluggnb, Jerk, Plugg],
        0.45,
    ),
    tag(
        "Instruments/Prism/Wobble Tape Keys",
        Keys,
        &[Plugg, Pluggnb, Jerk, Lofi],
        0.3,
    ),
    // Atlas.
    tag(
        "Instruments/Atlas/Frost Music Box",
        Bell,
        &[Plugg, Pluggnb, Jerk],
        0.8,
    ),
    tag(
        "Instruments/Atlas/Vault Tubular",
        Bell,
        &[Jerk, Rage, Plugg],
        0.6,
    ),
    tag(
        "Instruments/Atlas/Ice Celeste",
        Bell,
        &[Plugg, Jerk, Rage],
        0.85,
    ),
    tag(
        "Instruments/Atlas/Toy Glock Echo",
        Bell,
        &[Rage, Plugg, Jerk],
        0.9,
    ),
    tag(
        "Instruments/Atlas/Velvet Tine EP",
        Keys,
        &[Pluggnb, Plugg, Rnb, Jerk],
        0.45,
    ),
    tag(
        "Instruments/Atlas/Night Tine Stack",
        Keys,
        &[Pluggnb, Jerk, Rage],
        0.4,
    ),
    tag(
        "Instruments/Atlas/Chapel Drawbars",
        Keys,
        &[Jerk, Rage, Plugg],
        0.5,
    ),
    tag(
        "Instruments/Atlas/Toy Upright",
        Keys,
        &[Plugg, Jerk, Rage],
        0.7,
    ),
    tag(
        "Instruments/Atlas/Cathedral Ahh",
        Pad,
        &[Jerk, Rage, Plugg],
        0.45,
    ),
    tag(
        "Instruments/Atlas/Ghost Choir",
        Pad,
        &[Jerk, Pluggnb, Plugg, Rage],
        0.3,
    ),
    tag(
        "Instruments/Atlas/Velour Strings",
        Pad,
        &[Pluggnb, Plugg, Jerk],
        0.4,
    ),
    tag(
        "Instruments/Atlas/Haze Poly Saw",
        Pad,
        &[Rage, Jerk, Plugg],
        0.65,
    ),
    tag(
        "Instruments/Atlas/Pizz Section",
        Pluck,
        &[Plugg, Jerk, Pluggnb],
        0.55,
    ),
    tag(
        "Instruments/Atlas/Poly Saw Stab",
        Stab,
        &[Rage, Jerk, Plugg],
        0.7,
    ),
    tag(
        "Instruments/Atlas/Glass Pizz Pluck",
        Pluck,
        &[Pluggnb, Plugg, Rage],
        0.75,
    ),
    tag(
        "Instruments/Atlas/Choir Hit",
        Stab,
        &[Jerk, Rage, Plugg],
        0.5,
    ),
    tag(
        "Instruments/Atlas/Hollow Flute",
        Lead,
        &[Plugg, Pluggnb, Jerk],
        0.5,
    ),
    tag(
        "Instruments/Atlas/Ocarina Glide",
        Lead,
        &[Plugg, Rage, Jerk],
        0.6,
    ),
    tag(
        "Instruments/Atlas/Rom Round Bass",
        Bass,
        &[Pluggnb, Plugg, Jerk, Rage],
        0.25,
    ),
    // Grain Cloud.
    tag(
        "Instruments/Grain Cloud/Air Texture",
        Fx,
        &[Ambient, Cinematic],
        0.7,
    ),
    tag(
        "Instruments/Grain Cloud/Break Stutter",
        Perc,
        &[Dnb, Techno],
        0.6,
    ),
    tag(
        "Instruments/Grain Cloud/Frozen Lead",
        Lead,
        &[Ambient, Cinematic],
        0.55,
    ),
    tag(
        "Instruments/Grain Cloud/Glass Shimmer",
        Pad,
        &[Ambient, Cinematic],
        0.8,
    ),
    tag(
        "Instruments/Grain Cloud/Reverse Cloud",
        Fx,
        &[Ambient, Lofi],
        0.5,
    ),
    tag(
        "Instruments/Grain Cloud/Sub Swarm",
        Fx,
        &[Cinematic, Techno],
        0.2,
    ),
    // Stack.
    tag(
        "Instruments/Stack/Plugg Square Glide",
        Lead,
        &[Plugg, Pluggnb, Jerk],
        0.55,
    ),
    tag(
        "Instruments/Stack/Rage Portal Lead",
        Lead,
        &[Rage, Jerk, Plugg],
        0.85,
    ),
    tag(
        "Instruments/Stack/Jerk Saw Pluck",
        Pluck,
        &[Jerk, Rage, Plugg],
        0.65,
    ),
    tag(
        "Instruments/Stack/Plugg Candy Pluck",
        Pluck,
        &[Plugg, Pluggnb, Jerk],
        0.6,
    ),
    tag(
        "Instruments/Stack/Rage Grit Bass",
        Bass,
        &[Rage, Jerk, Plugg],
        0.45,
    ),
    tag(
        "Instruments/Stack/Jerk Air Pad",
        Pad,
        &[Jerk, Plugg, Rage, Pluggnb],
        0.4,
    ),
    tag("Instruments/Stack/Acid Line", Bass, &[Techno, House], 0.6),
    tag("Instruments/Stack/Anthem Stack", Lead, &[Pop, House], 0.8),
    tag(
        "Instruments/Stack/Brass Section",
        Stab,
        &[Cinematic, Pop],
        0.6,
    ),
    tag("Instruments/Stack/Chord Stabs", Stab, &[House, Techno], 0.6),
    tag("Instruments/Stack/FM Keys", Keys, &[Rnb, Pop], 0.55),
    tag("Instruments/Stack/Gated Pad", Pad, &[Techno, House], 0.5),
    tag("Instruments/Stack/Glide Lead", Lead, &[Pop, Dnb], 0.7),
    tag("Instruments/Stack/Ice Pluck", Pluck, &[Pop, Trap], 0.75),
    tag(
        "Instruments/Stack/Noise Riser",
        Fx,
        &[House, Techno, Pop],
        0.7,
    ),
    tag(
        "Instruments/Stack/Offbeat Bass",
        Bass,
        &[House, Techno],
        0.4,
    ),
    tag(
        "Instruments/Stack/Phase Strings",
        Pad,
        &[Cinematic, Pop],
        0.55,
    ),
    tag("Instruments/Stack/Ring Bell", Bell, &[Ambient, Pop], 0.75),
    tag(
        "Instruments/Stack/Rolling Arp",
        Arp,
        &[House, Techno, Dnb],
        0.6,
    ),
    tag("Instruments/Stack/Skyline Lead", Lead, &[Pop, House], 0.75),
    tag(
        "Instruments/Stack/Rage Supersaw",
        Lead,
        &[Rage, Trap, Drill],
        0.85,
    ),
    tag("Instruments/Stack/Sparkle Arp", Arp, &[Pop, Ambient], 0.8),
    tag("Instruments/Stack/Sync Sweep", Fx, &[Techno, Dnb], 0.65),
    tag(
        "Instruments/Stack/Vowel Choir",
        Pad,
        &[Ambient, Cinematic],
        0.5,
    ),
    tag("Instruments/Stack/Wide Pad", Pad, &[Pop, Ambient], 0.55),
    // Genre pack.
    tag(
        "Instruments/Thump/Drill Slide 808",
        SubBass,
        &[Drill, UkJerk, Trap],
        0.2,
    ),
    tag(
        "Instruments/Thump/Drill Dark 808",
        SubBass,
        &[Drill, Trap],
        0.25,
    ),
    keyed(
        "Instruments/Bass Drum/Drill Tight Kick",
        Kick,
        &[Drill, Trap],
        0.55,
        KICK_KEY,
    ),
    tag(
        "Instruments/Stack/Drill Dark Choir Pad",
        Pad,
        &[Drill, Cinematic],
        0.25,
    ),
    tag(
        "Instruments/Hex FM/Drill Minor Bell",
        Bell,
        &[Drill, Trap],
        0.45,
    ),
    tag(
        "Instruments/Stack/Drill Pizz Pluck",
        Pluck,
        &[Drill, Cinematic],
        0.4,
    ),
    keyed(
        "Instruments/Bass Drum/Jersey Club Kick",
        Kick,
        &[JerseyClub, House],
        0.65,
        KICK_KEY,
    ),
    tag(
        "Instruments/Thump/Jersey Bounce 808",
        SubBass,
        &[JerseyClub, Trap],
        0.35,
    ),
    tag(
        "Instruments/Stack/Jersey Club Vox Stab",
        Stab,
        &[JerseyClub, House],
        0.6,
    ),
    tag(
        "Instruments/Stack/Jersey Club Chop Lead",
        Lead,
        &[JerseyClub, Pop],
        0.75,
    ),
    tag(
        "Instruments/Hex FM/Jersey Club Synth Pluck",
        Pluck,
        &[JerseyClub, Pop],
        0.65,
    ),
    tag(
        "Instruments/Thump/UK Jerk Held 808",
        SubBass,
        &[UkJerk, Jerk],
        0.15,
    ),
    tag(
        "Instruments/Stack/UK Jerk Square Lead",
        Lead,
        &[UkJerk, Jerk],
        0.6,
    ),
    tag(
        "Instruments/Stack/UK Jerk Grime Bass",
        Bass,
        &[UkJerk, Drill],
        0.4,
    ),
    tag(
        "Instruments/Hex FM/UK Jerk Glass Bell",
        Bell,
        &[UkJerk, Jerk],
        0.7,
    ),
    tag(
        "Instruments/Stack/UK Jerk Night Pad",
        Pad,
        &[UkJerk, Jerk],
        0.35,
    ),
    tag(
        "Instruments/Stack/DnB Reese Bass",
        Bass,
        &[Dnb, Techno],
        0.35,
    ),
    tag("Instruments/Stack/DnB Neuro Growl", Bass, &[Dnb], 0.55),
    tag("Instruments/Thump/DnB Rolling Sub", SubBass, &[Dnb], 0.1),
    keyed(
        "Instruments/Bass Drum/DnB Snappy Kick",
        Kick,
        &[Dnb],
        0.7,
        KICK_KEY,
    ),
    tag(
        "Instruments/Stack/DnB Liquid Pad",
        Pad,
        &[Dnb, Ambient],
        0.5,
    ),
    tag(
        "Instruments/Thump/Trap Punch 808",
        SubBass,
        &[Trap, Rage],
        0.3,
    ),
    tag(
        "Instruments/Hex FM/Trap Dark Bell",
        Bell,
        &[Trap, Drill],
        0.35,
    ),
    tag(
        "Instruments/Stack/Trap Flute Lead",
        Lead,
        &[Trap, Plugg],
        0.5,
    ),
    tag(
        "Instruments/Thump/Jerk Held 808",
        SubBass,
        &[Jerk, UkJerk],
        0.2,
    ),
    tag(
        "Instruments/Stack/Jerk Skip Lead",
        Lead,
        &[Jerk, UkJerk],
        0.65,
    ),
    tag(
        "Instruments/Hex FM/Jerk Toy Bell",
        Bell,
        &[Jerk, Plugg],
        0.6,
    ),
    tag(
        "Instruments/Hex FM/Plugg Glass Keys",
        Keys,
        &[Plugg, Pluggnb],
        0.55,
    ),
    tag(
        "Instruments/Thump/Plugg Soft 808",
        SubBass,
        &[Plugg, Pluggnb],
        0.15,
    ),
    tag(
        "Instruments/Stack/Plugg Dream Pad",
        Pad,
        &[Plugg, Pluggnb],
        0.45,
    ),
    tag(
        "Instruments/Hex FM/Pluggnb Silk EP",
        Keys,
        &[Pluggnb, Rnb],
        0.45,
    ),
    tag(
        "Instruments/Stack/Pluggnb Velvet Lead",
        Lead,
        &[Pluggnb, Plugg],
        0.4,
    ),
    tag(
        "Instruments/Thump/Pluggnb Round 808",
        SubBass,
        &[Pluggnb, Rnb],
        0.1,
    ),
    tag("Instruments/Thump/Rage Blown 808", SubBass, &[Rage], 0.45),
    tag("Instruments/Stack/Rage Siren Lead", Lead, &[Rage], 0.8),
    tag("Instruments/Stack/Rage Stadium Pad", Pad, &[Rage, Pop], 0.7),
    keyed(
        "Instruments/Bass Drum/House Round Kick",
        Kick,
        &[House],
        0.5,
        KICK_KEY,
    ),
    tag(
        "Instruments/Stack/House Rubber Bass",
        Bass,
        &[House, Techno],
        0.45,
    ),
    tag(
        "Instruments/Hex FM/House Organ Keys",
        Keys,
        &[House, Pop],
        0.6,
    ),
    keyed(
        "Instruments/Bass Drum/Techno Rumble Kick",
        Kick,
        &[Techno],
        0.45,
        KICK_KEY,
    ),
    tag(
        "Instruments/Stack/Techno Acid Line",
        Bass,
        &[Techno, House],
        0.6,
    ),
    tag(
        "Instruments/Stack/Techno Dark Stab",
        Stab,
        &[Techno, Dnb],
        0.4,
    ),
    tag("Instruments/Hex FM/Lofi Warm EP", Keys, &[Lofi, Rnb], 0.3),
    tag("Instruments/Stack/Lofi Soft Bass", Bass, &[Lofi, Rnb], 0.2),
    tag("Instruments/Stack/Lofi Muted Pluck", Pluck, &[Lofi], 0.3),
    tag(
        "Instruments/Hex FM/RnB Satin EP",
        Keys,
        &[Rnb, Pluggnb],
        0.45,
    ),
    tag("Instruments/Stack/RnB Smooth Pad", Pad, &[Rnb, Lofi], 0.35),
    tag("Instruments/Thump/RnB Soft Sub", SubBass, &[Rnb, Pop], 0.1),
    tag(
        "Instruments/Stack/Pop Bright Pluck",
        Pluck,
        &[Pop, House],
        0.75,
    ),
    tag("Instruments/Stack/Pop Hook Lead", Lead, &[Pop], 0.7),
    tag(
        "Instruments/Hex FM/Pop Sparkle Bell",
        Bell,
        &[Pop, Ambient],
        0.75,
    ),
    tag(
        "Instruments/Stack/Ambient Glacier Pad",
        Pad,
        &[Ambient, Cinematic],
        0.35,
    ),
    tag(
        "Instruments/Hex FM/Ambient Glass Drift",
        Bell,
        &[Ambient, Cinematic],
        0.55,
    ),
    tag(
        "Instruments/Stack/Ambient Air Drone",
        Fx,
        &[Ambient, Cinematic],
        0.3,
    ),
    tag(
        "Instruments/Stack/Cinematic Brass Swell",
        Stab,
        &[Cinematic],
        0.45,
    ),
    tag(
        "Instruments/Stack/Cinematic Low Pulse",
        Bass,
        &[Cinematic, Techno],
        0.25,
    ),
    tag(
        "Instruments/Stack/Cinematic Dark Strings",
        Pad,
        &[Cinematic, Ambient],
        0.3,
    ),
];

// Insert effects as plain-unit parameters. EQ: "Low cut on" turns on the
// high-pass, "High cut on" the low-pass. Distortion shape 1 is soft clip.
// Delay sync 3 is 1/8, 4 is 1/8 dotted.
const HIGH_PASS_150: FxStep = FxStep {
    processor: EQ_ID,
    values: &[("Low cut on", 1.0), ("Low cut freq", 150.0)],
};
const HIGH_PASS_200: FxStep = FxStep {
    processor: EQ_ID,
    values: &[("Low cut on", 1.0), ("Low cut freq", 200.0)],
};
const HIGH_PASS_400: FxStep = FxStep {
    processor: EQ_ID,
    values: &[("Low cut on", 1.0), ("Low cut freq", 400.0)],
};
const SUB_LOW_PASS: FxStep = FxStep {
    processor: EQ_ID,
    values: &[
        ("Low cut on", 1.0),
        ("Low cut freq", 25.0),
        ("High cut on", 1.0),
        ("High cut freq", 250.0),
    ],
};
const BASS_EQ: FxStep = FxStep {
    processor: EQ_ID,
    values: &[
        ("Low cut on", 1.0),
        ("Low cut freq", 30.0),
        ("High cut on", 1.0),
        ("High cut freq", 5_000.0),
    ],
};
const KICK_EQ: FxStep = FxStep {
    processor: EQ_ID,
    values: &[
        ("Low cut on", 1.0),
        ("Low cut freq", 25.0),
        ("Peak 1 freq", 350.0),
        ("Peak 1 gain", -3.0),
    ],
};
const SOFT_SATURATION: FxStep = FxStep {
    processor: DISTORTION_ID,
    values: &[("Shape", 1.0), ("Drive", 6.0), ("Mix", 0.35)],
};
/// Drives only what sits above 110 Hz, so a sub gains harmonics that small
/// speakers can play while its fundamental stays clean and mono.
const SUB_GRIT: FxStep = FxStep {
    processor: FLOORLINE_ID,
    values: &[("Split", 110.0), ("Drive", 9.0), ("Mix", 0.6)],
};
const CLIP: FxStep = FxStep {
    processor: SOFT_CLIPPER_ID,
    values: &[("Threshold", -2.0)],
};
const GLUE: FxStep = FxStep {
    processor: COMPRESSOR_ID,
    values: &[("Threshold", -18.0), ("Ratio", 3.0)],
};
const SMALL_ROOM: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[("Size", 0.3), ("Decay", 900.0), ("Mix", 0.15)],
};
const PLATE: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[("Size", 0.55), ("Decay", 2_200.0), ("Mix", 0.22)],
};
const HALL: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[("Size", 0.75), ("Decay", 4_000.0), ("Mix", 0.3)],
};
const BIG_SPACE: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[("Size", 0.9), ("Decay", 6_000.0), ("Mix", 0.4)],
};
const EIGHTH_ECHO: FxStep = FxStep {
    processor: DELAY_ID,
    values: &[("Sync", 3.0), ("Feedback", 0.3), ("Mix", 0.18)],
};
const DOTTED_ECHO: FxStep = FxStep {
    processor: DELAY_ID,
    values: &[
        ("Sync", 4.0),
        ("Feedback", 0.35),
        ("Mix", 0.22),
        ("Ping-pong", 1.0),
    ],
};

const LEAD_SQUASH: FxStep = FxStep {
    processor: TRISQUASH_ID,
    values: &[("Depth", 0.6), ("Time", 0.35), ("Output", -2.0)],
};
const BASS_SQUASH: FxStep = FxStep {
    processor: TRISQUASH_ID,
    values: &[("Depth", 0.45), ("Time", 0.6), ("Output", -1.5)],
};

/// Floorline pushed hard with the asymmetric shape, for distorted rage 808s.
const RAGE_GRIT: FxStep = FxStep {
    processor: FLOORLINE_ID,
    values: &[
        ("Split", 120.0),
        ("Drive", 26.0),
        ("Shape", 3.0),
        ("Output", -4.0),
    ],
};
/// Floorline kept gentle with a lifted sub, for deep jerk subs.
const JERK_WEIGHT: FxStep = FxStep {
    processor: FLOORLINE_ID,
    values: &[("Split", 90.0), ("Drive", 10.0), ("Sub level", 2.0)],
};
/// The distortion's Thicken shape, for rage bass with harmonics.
const THICKEN: FxStep = FxStep {
    processor: DISTORTION_ID,
    values: &[("Shape", 4.0), ("Drive", 12.0), ("Mix", 0.5)],
};
/// A plate with shimmer an octave up, for wide rage leads.
const SHIMMER_PLATE: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[
        ("Size", 0.6),
        ("Decay", 2_500.0),
        ("Mix", 0.25),
        ("Shimmer", 0.35),
    ],
};
/// Reverb in Cloud mode, for soft plugg bells and ambient pads.
const CLOUD: FxStep = FxStep {
    processor: REVERB_ID,
    values: &[
        ("Mode", 1.0),
        ("Size", 0.8),
        ("Decay", 5_000.0),
        ("Mix", 0.3),
    ],
};
/// A dotted eighth echo smeared into a wash.
const SMEAR_ECHO: FxStep = FxStep {
    processor: DELAY_ID,
    values: &[
        ("Sync", 4.0),
        ("Feedback", 0.35),
        ("Smear", 0.5),
        ("Mix", 0.2),
    ],
};
/// Shift's step gate on sixteenths with every fourth step cut, the jerk
/// lead chop.
const JERK_CHOP: FxStep = FxStep {
    processor: SHIFT_ID,
    values: &[
        ("Gate", 1.0),
        ("Gate Rate", 1.0),
        ("Step 2 On", 0.0),
        ("Step 6 On", 0.0),
        ("Step 10 On", 0.0),
        ("Step 14 On", 0.0),
    ],
};
/// A little Undertow Submerge at half mix, for hazy plugg keys.
const PLUGG_HAZE: FxStep = FxStep {
    processor: UNDERTOW_ID,
    values: &[("Submerge", 0.25), ("Wow", 0.15), ("Mix", 0.5)],
};
/// Undertow Age, for worn lo-fi keys.
const TAPE: FxStep = FxStep {
    processor: UNDERTOW_ID,
    values: &[("Age", 0.45), ("Mix", 0.8)],
};
/// Dust Deck wear with a little crackle, for dusty lo-fi plucks.
const DUSTY_MELODY: FxStep = FxStep {
    processor: DUSTDECK_ID,
    values: &[
        ("Wear", 0.4),
        ("Tape speed", 1.0),
        ("Crackle", 0.3),
        ("Mix", 0.8),
    ],
};
/// Light Dust Deck tape, for trap bells that should sound sampled.
const LIGHT_TAPE: FxStep = FxStep {
    processor: DUSTDECK_ID,
    values: &[
        ("Tape speed", 2.0),
        ("Wow", 0.15),
        ("Saturation", 0.25),
        ("Hiss", 0.1),
    ],
};
/// A quiet Grain Haze cloud under an ambient pad.
const GRAIN_BED: FxStep = FxStep {
    processor: GRAINHAZE_ID,
    values: &[("Grain Size", 250.0), ("Density", 32.0), ("Mix", 0.3)],
};

/// Floorline a little harder than the sub recipe, for gliding drill 808s
/// that must cut through on phones.
const DRILL_GRIT: FxStep = FxStep {
    processor: FLOORLINE_ID,
    values: &[("Split", 100.0), ("Drive", 14.0), ("Mix", 0.7)],
};

/// Chains that replace a role's recipe in one genre. Roles a genre leaves
/// out keep the role's recipe.
pub(super) const GENRE_FX_RECIPES: &[(Genre, FxRecipe)] = &[
    (
        Rage,
        FxRecipe {
            role: SubBass,
            steps: &[SUB_LOW_PASS, RAGE_GRIT, BASS_SQUASH, CLIP],
        },
    ),
    (
        Rage,
        FxRecipe {
            role: Bass,
            steps: &[BASS_EQ, THICKEN],
        },
    ),
    (
        Rage,
        FxRecipe {
            role: Lead,
            steps: &[HIGH_PASS_200, LEAD_SQUASH, SHIMMER_PLATE, DOTTED_ECHO],
        },
    ),
    (
        Jerk,
        FxRecipe {
            role: SubBass,
            steps: &[SUB_LOW_PASS, JERK_WEIGHT, BASS_SQUASH, CLIP],
        },
    ),
    (
        Jerk,
        FxRecipe {
            role: Lead,
            steps: &[HIGH_PASS_200, JERK_CHOP, LEAD_SQUASH, PLATE],
        },
    ),
    (
        UkJerk,
        FxRecipe {
            role: Lead,
            steps: &[HIGH_PASS_200, JERK_CHOP, LEAD_SQUASH, PLATE],
        },
    ),
    (
        Plugg,
        FxRecipe {
            role: Bell,
            steps: &[HIGH_PASS_200, PLUGG_HAZE, CLOUD, SMEAR_ECHO],
        },
    ),
    (
        Plugg,
        FxRecipe {
            role: Keys,
            steps: &[HIGH_PASS_150, PLUGG_HAZE, CLOUD],
        },
    ),
    (
        Pluggnb,
        FxRecipe {
            role: Keys,
            steps: &[HIGH_PASS_150, PLUGG_HAZE, CLOUD],
        },
    ),
    (
        Lofi,
        FxRecipe {
            role: Keys,
            steps: &[HIGH_PASS_150, TAPE, PLATE],
        },
    ),
    (
        Lofi,
        FxRecipe {
            role: Pluck,
            steps: &[HIGH_PASS_150, DUSTY_MELODY, PLATE],
        },
    ),
    (
        Trap,
        FxRecipe {
            role: Bell,
            steps: &[HIGH_PASS_200, LIGHT_TAPE, HALL],
        },
    ),
    (
        Ambient,
        FxRecipe {
            role: Pad,
            steps: &[HIGH_PASS_200, GRAIN_BED, CLOUD],
        },
    ),
    (
        Drill,
        FxRecipe {
            role: SubBass,
            steps: &[SUB_LOW_PASS, DRILL_GRIT, BASS_SQUASH, CLIP],
        },
    ),
    (
        UkJerk,
        FxRecipe {
            role: SubBass,
            steps: &[SUB_LOW_PASS, JERK_WEIGHT, BASS_SQUASH, CLIP],
        },
    ),
    (
        JerseyClub,
        FxRecipe {
            role: Kick,
            steps: &[KICK_EQ, GLUE, CLIP],
        },
    ),
    (
        Techno,
        FxRecipe {
            role: Kick,
            steps: &[KICK_EQ, SOFT_SATURATION, SMALL_ROOM, CLIP],
        },
    ),
    (
        Dnb,
        FxRecipe {
            role: Bass,
            steps: &[BASS_EQ, THICKEN, GLUE],
        },
    ),
    (
        House,
        FxRecipe {
            role: Keys,
            steps: &[HIGH_PASS_150, EIGHTH_ECHO, PLATE],
        },
    ),
    (
        Rnb,
        FxRecipe {
            role: Keys,
            steps: &[HIGH_PASS_150, GLUE, PLATE],
        },
    ),
    (
        Cinematic,
        FxRecipe {
            role: Pad,
            steps: &[HIGH_PASS_200, BIG_SPACE],
        },
    ),
];

/// Genres of the factory effect presets made for a style, best first.
/// Instrument presets carry theirs in `TAGS`.
pub(super) const EFFECT_GENRES: &[(&str, &[Genre])] = &[
    ("Effects/Weave/Vocal Chop Shop", &[Trap, House, Rnb]),
    ("Effects/Weave/Parallel Drum Crush", &[Trap, Techno, Dnb]),
    ("Effects/Weave/Attic Tape", &[Lofi]),
    ("Effects/Shift/Jerk Lead Chop", &[Jerk, UkJerk]),
    ("Effects/Shift/Rage Stutter Gate", &[Rage]),
    ("Effects/Shift/Plugg Triplet Gate", &[Plugg]),
    ("Effects/Shift/Pluggnb Swing Gate", &[Pluggnb, Plugg]),
    ("Effects/Floorline/Rage 808 Grit", &[Rage, Trap]),
    ("Effects/Floorline/Jerk Sub Weight", &[Jerk, UkJerk]),
    ("Effects/Floorline/Plugg Warm 808", &[Plugg, Pluggnb]),
    ("Effects/Undertow/Lofi Cassette", &[Lofi]),
    ("Effects/Undertow/Plugg Haze", &[Plugg, Pluggnb]),
    ("Effects/Undertow/Drowned Memory", &[Ambient, Lofi]),
    ("Effects/Grain Haze/Rage Octave Cloud", &[Rage]),
    ("Effects/Grain Haze/Plugg Shimmer Dust", &[Plugg, Pluggnb]),
    ("Effects/Dust Deck/Light Tape", &[Trap, Lofi]),
    ("Effects/Dust Deck/Worn Cassette", &[Lofi]),
    ("Effects/Dust Deck/Dusty Vinyl", &[Lofi, Trap]),
    ("Effects/Dust Deck/Broken VHS", &[Jerk, UkJerk]),
    ("Effects/Dust Deck/Lofi Melody", &[Lofi]),
    ("Effects/Dust Deck/Plugg Dust", &[Plugg, Pluggnb]),
    (
        "Effects/Grain Haze/Ambient Drift Bed",
        &[Ambient, Cinematic],
    ),
];

/// One insert chain recipe per role.
pub(super) const FX_RECIPES: &[FxRecipe] = &[
    FxRecipe {
        role: Kick,
        steps: &[KICK_EQ, CLIP],
    },
    FxRecipe {
        role: Snare,
        steps: &[HIGH_PASS_150, SMALL_ROOM],
    },
    FxRecipe {
        role: Clap,
        steps: &[HIGH_PASS_200, SMALL_ROOM],
    },
    FxRecipe {
        role: Hat,
        steps: &[HIGH_PASS_400],
    },
    FxRecipe {
        role: Perc,
        steps: &[HIGH_PASS_150, SMALL_ROOM],
    },
    FxRecipe {
        role: SubBass,
        steps: &[SUB_LOW_PASS, SUB_GRIT, BASS_SQUASH, CLIP],
    },
    FxRecipe {
        role: Bass,
        steps: &[BASS_EQ, SOFT_SATURATION],
    },
    FxRecipe {
        role: Pad,
        steps: &[HIGH_PASS_200, HALL],
    },
    FxRecipe {
        role: Keys,
        steps: &[HIGH_PASS_150, PLATE],
    },
    FxRecipe {
        role: Pluck,
        steps: &[HIGH_PASS_150, EIGHTH_ECHO, PLATE],
    },
    FxRecipe {
        role: Lead,
        steps: &[HIGH_PASS_200, LEAD_SQUASH, DOTTED_ECHO, PLATE],
    },
    FxRecipe {
        role: Arp,
        steps: &[HIGH_PASS_200, DOTTED_ECHO],
    },
    FxRecipe {
        role: Bell,
        steps: &[HIGH_PASS_200, HALL],
    },
    FxRecipe {
        role: Stab,
        steps: &[HIGH_PASS_150, GLUE, PLATE],
    },
    FxRecipe {
        role: Fx,
        steps: &[HIGH_PASS_200, BIG_SPACE],
    },
];
