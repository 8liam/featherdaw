//! Numbers behind the listening tools.

/// Sample rate of the renders these tools measure.
pub(super) const LISTEN_RATE: u32 = 44_100;
/// Folder in the cache directory pictures go to when the call names none.
pub(super) const PICTURES_DIR: &str = "Pictures";
/// Most panels in one picture.
pub(super) const PANELS_MAX: usize = 6;

/// Tempo an audition is played at: one beat is half a second.
pub(super) const AUDITION_BPM: f64 = 120.0;
/// Ticks per second at `AUDITION_BPM`.
pub(super) const AUDITION_TICKS_PER_SEC: f64 = 192.0;
/// How long an audition note is held when the call does not say.
pub(super) const AUDITION_HOLD_SECS: f64 = 1.0;
/// Longest hold.
pub(super) const AUDITION_HOLD_MAX_SECS: f64 = 8.0;
/// Room for the release and echoes after each note.
pub(super) const AUDITION_TAIL_SECS: f64 = 1.5;
/// Velocity of audition notes.
pub(super) const AUDITION_VELOCITY: f32 = 0.8;
/// Most sounds in one call.
pub(super) const AUDITION_SOUNDS_MAX: usize = 24;
/// Most keys per sound.
pub(super) const AUDITION_KEYS_MAX: usize = 8;
/// Key played when the call and the sound name none.
pub(super) const AUDITION_KEY: u8 = 60;
/// Loudness `gain_to_match_db` brings every sound to.
pub(super) const AUDITION_MATCH_LUFS: f32 = -20.0;
/// A tail ends once it is this far under the held note.
pub(super) const TAIL_DROP_DB: f32 = 40.0;
/// Window for attack and tail times, in seconds.
pub(super) const ENVELOPE_WINDOW_SECS: f32 = 0.005;
/// The attack ends within this many dB of the loudest window.
pub(super) const ATTACK_REACHED_DB: f32 = 3.0;
/// More cents off the written note than this is reported as out of tune.
pub(super) const TUNE_LIMIT_CENTS: f32 = 15.0;
/// C6: energy above it makes a voice sound small.
pub(super) const HIGH_VOICE_HZ: f32 = 1_046.5;

/// Edges of the reported bands, in Hz.
pub(super) const BANDS: [(&str, f32, f32); 6] = [
    ("sub_20_60", 20.0, 60.0),
    ("bass_60_120", 60.0, 120.0),
    ("low_mid_120_400", 120.0, 400.0),
    ("mid_400_2k", 400.0, 2_000.0),
    ("presence_2k_6k", 2_000.0, 6_000.0),
    ("air_6k_20k", 6_000.0, 22_000.0),
];
/// Everything the ear hears.
pub(super) const FULL: (f32, f32) = (20.0, 22_000.0);
/// The low end that belongs in the middle.
pub(super) const LOW_END: (f32, f32) = (20.0, 120.0);
/// Above the kick and bass, where parts compete.
pub(super) const ABOVE_BASS_HZ: f32 = 200.0;
/// Where kick and bass compete.
pub(super) const KICK_BASS: (f32, f32) = (30.0, 150.0);
/// Where a bright hit turns harsh.
pub(super) const HARSH: (f32, f32) = (2_500.0, 6_000.0);
/// The body harshness is read against.
pub(super) const BODY: (f32, f32) = (300.0, 2_000.0);

/// A part counts as heard down to this many dB under the rest.
pub(super) const HEARD_MARGIN_DB: f32 = 6.0;
/// Under this share a lead is lost.
pub(super) const LEAD_HEARD_MIN: f32 = 0.55;
/// A lead this far over the rest sounds alone. Of 25 beats their owner liked
/// none went past 6.5 dB; 5 of 16 rejected ones did.
pub(super) const LEAD_ALONE_DB: f32 = 7.0;
/// Under this share any other part adds clutter more than music.
pub(super) const PART_HEARD_MIN: f32 = 0.08;
/// Under this share the kick is lost under the bass.
pub(super) const KICK_HEARD_MIN: f32 = 0.45;
/// Dips of the master chain deeper than this pump the melody.
pub(super) const DIP_MAX_DB: f32 = 3.0;
/// Peaks above this have no room left for encoding.
pub(super) const PEAK_MAX_DBFS: f32 = -0.3;
/// Under this distance from peak to RMS a mix sounds flat.
pub(super) const CREST_MIN_DB: f32 = 6.5;
/// Low end with more side than this wanders between speakers.
pub(super) const LOW_WIDTH_MAX_DB: f32 = -14.0;
/// More side than this disappears on one speaker.
pub(super) const WIDTH_MAX_DB: f32 = -2.0;
/// Less side than this reads as mono.
pub(super) const WIDTH_MIN_DB: f32 = -18.0;
/// Harsh band over the body, in dB.
pub(super) const HARSH_MAX_DB: f32 = -3.0;
/// Rise of the harsh band between sections, in dB, on top of the level.
pub(super) const HARSH_JUMP_DB: f32 = 7.0;
/// Loudest and quietest section closer than this, in LU: no dynamics.
pub(super) const SECTION_SPREAD_MIN_LU: f32 = 1.5;
/// Fewest sections for that to matter.
pub(super) const SECTION_SPREAD_MIN_SECTIONS: usize = 4;
/// Low end of a part that is no kick or bass, against the bass, in dB.
pub(super) const RUMBLE_MAX_DB: f32 = -6.0;
/// Distance from the genre's or reference's loudness worth a finding, in LU.
pub(super) const LOUDNESS_LIMIT_LU: f32 = 2.0;
/// Distance from a reference's band balance worth a finding, in dB.
pub(super) const BALANCE_LIMIT_DB: f32 = 4.0;
/// Largest fader move a finding suggests, in dB.
pub(super) const FADER_STEP_MAX_DB: f32 = 6.0;
/// Starts of words that name a lead.
pub(super) const LEAD_WORDS: [&str; 7] =
    ["lead", "melody", "hook", "vocal", "vox", "topline", "main"];
/// Starts of words that name a track that only returns effects.
pub(super) const RETURN_WORDS: [&str; 6] = ["reverb", "verb", "delay", "echo", "return", "fx"];

/// Most places a finding lists.
pub(super) const PLACES_MAX: usize = 6;
/// Longest stretch of a pattern that is read, in bars.
pub(super) const BARS_READ_MAX: u64 = 32;
/// A bass whose lowest note is above C3 leaves the low end empty.
pub(super) const BASS_LOW_MAX_KEY: u8 = 48;
/// Steps in one direction before a line sounds like an exercise.
pub(super) const RUN_MAX: usize = 5;
/// Onsets per bar from which a line counts as a tune and not a pad.
pub(super) const BUSY_ONSETS_PER_BAR: f32 = 3.0;
/// Under this off-beat share a tune sits on the beat.
pub(super) const ON_BEAT_MAX: f32 = 0.15;
/// Loops shorter than this may repeat every bar.
pub(super) const LOOP_BARS_MIN: f32 = 4.0;
/// Share of repeated bars at which nothing changes any more: 3 of 4.
pub(super) const SAME_BARS_MAX: f32 = 0.75;
/// Hits per bar from which one velocity sounds like a machine gun.
pub(super) const MACHINE_GUN_PER_BAR: f32 = 8.0;
/// Least velocity spread for such a lane.
pub(super) const MACHINE_GUN_SPREAD: f32 = 0.05;
/// Starts of words that name a lane whose key is no pitch.
pub(super) const EFFECT_WORDS: [&str; 13] = [
    "fx", "impact", "riser", "crash", "reverse", "sweep", "noise", "swell", "chop", "chant",
    "siren", "tag", "atmos",
];
