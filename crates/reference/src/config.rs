//! Thresholds, defaults and tool text. Every number the planner and the
//! comparison use lives here.

/// MCP tool names and descriptions.
pub mod tools {
    /// Log name of the tool group.
    pub const PROVIDER: &str = "reference";
    /// Name of the analysis tool.
    pub const ANALYZE: &str = "analyze_reference";
    /// Name of the planning tool.
    pub const PLAN: &str = "plan_from_reference";
    /// Name of the building tool.
    pub const BUILD: &str = "build_from_reference";
    /// Name of the comparison tool.
    pub const COMPARE: &str = "compare_to_reference";

    /// Ends the `analyze_reference` description: how the four tools work
    /// together. The other three point at it with `LOOP_POINTER`.
    pub const LOOP: &str = " Iterate: analyze_reference (check confidences, pass overrides for \
fields you know better) -> build_from_reference -> compare_to_reference -> apply its \
suggestions or rebuild with new overrides or seed -> compare_to_reference again. The reference \
is read only and never placed on the playlist. Style, not copy: tempo, key, chord loop, groove, \
structure, sounds and mix targets are reused; melodies are new.";
    /// Ends the other reference tool descriptions.
    pub const LOOP_POINTER: &str = " analyze_reference describes the loop with \
build_from_reference and compare_to_reference.";

    /// Description of `analyze_reference`.
    pub const ANALYZE_DESCRIPTION: &str = "Analyze a reference song (absolute path to an audio \
file, may be outside the library) and derive a style profile: tempo, key, chord loop with \
numerals, cleaned drum grid, bass busyness and per-beat pattern, sections with the parts that \
play in each, sound roles, nearest genre and mix targets (LUFS, crest, band balance, tilt, \
width). Every field has a confidence from 0 to 1 and a source (analyzed, override, derived or \
default). Overrides (bpm, key, genre, progression, time_signature, half_time) replace analyzed \
values. Changes nothing.";
    /// Description of `plan_from_reference`.
    pub const PLAN_DESCRIPTION: &str = "Plan a new song in a reference's style without editing: \
returns the style profile and a staged command plan (tempo, channels with palette presets, \
patterns per section with drums from the reference grid, chords from its loop, a bass locked to \
its kick, a new lead motif, the playlist arrangement of its sections, insert effects and a \
master chain aimed at its loudness). Options: seed, similarity (close or loose), bars, parts. \
Apply it with mix_apply_suggestions, or call build_from_reference.";
    /// Description of `build_from_reference`.
    pub const BUILD_DESCRIPTION: &str = "Plan like plan_from_reference and apply the plan to the \
open project, one undo step per stage. Call new_project first for a fresh song. With mix=true \
the mix assistant's plan (mix_analyze, aimed at the reference loudness) is appended.";
    /// Description of `compare_to_reference`.
    pub const COMPARE_DESCRIPTION: &str = "Render the open project (or read rendered_path), \
analyze it and score it 0 to 100 against the reference: tempo, key, chord loop, drum grid, \
section energy curve, band balance, loudness and width, with per-dimension diffs and concrete \
suggestions phrased as tool calls.";
    /// Appended to every reference tool description.
    pub const MODE_NOTE: &str = " Plans use built-in processors only. In live mode \
plan_from_reference and build_from_reference read the project from its file, so call \
save_project first (again after building, before the next plan).";
}

/// Analysis cache.
pub mod cache {
    /// Most analyses kept in memory.
    pub const MAX_ENTRIES: usize = 16;
}

/// Profile derivation.
pub mod profile {
    /// Sixteenth steps per beat.
    pub const STEPS_PER_BEAT: usize = 4;
    /// Beats per bar the analyzer assumes.
    pub const ANALYZER_BEATS_PER_BAR: u8 = 4;
    /// Beat unit of the analyzer's bars.
    pub const ANALYZER_BEAT_UNIT: u8 = 4;
    /// Confidence given to the analyzer's 4/4 assumption.
    pub const ASSUMED_METER_CONFIDENCE: f32 = 0.5;
    /// Confidence of the genre guess, which only picks defaults.
    pub const GENRE_GUESS_CONFIDENCE: f32 = 0.4;
    /// Beats per chord when the reference has no loop.
    pub const DEFAULT_BEATS_PER_CHORD: u32 = 4;

    /// A kick step is the tail of the step before when it is below this
    /// share of it.
    pub const KICK_TAIL_RATIO: f32 = 0.8;
    /// A snare step is hat leakage when it is below this share of the hat
    /// value on the same step.
    pub const SNARE_HAT_LEAK_RATIO: f32 = 0.5;
    /// A hat step is kick or snare leakage when it is below this share of
    /// the stronger of the two on the same step.
    pub const HAT_LEAK_RATIO: f32 = 0.9;
    /// Grid values below this are dropped.
    pub const MIN_HIT: f32 = 0.15;
    /// In close mode, grid values at or above this always play.
    pub const SOLID_HIT: f32 = 0.55;
    /// Kick share on the four beats against the off steps that reads as
    /// four-on-the-floor.
    pub const FOUR_FLOOR_MARGIN: f32 = 0.5;

    /// A part plays in a section when its activity reaches this.
    pub const PART_ON: f32 = 0.5;
    /// The lead plays when its activity reaches this (lead activity is rough).
    pub const LEAD_ON: f32 = 0.6;
    /// Bass confidence below which the per-beat pattern is not used.
    pub const BASS_PATTERN_MIN_CONFIDENCE: f32 = 0.4;
    /// Share of a beat position's observations an interval needs to be kept.
    pub const BASS_PATTERN_MIN_SHARE: f32 = 0.5;

    /// Texture sustain above which chords are held.
    pub const SUSTAINED_TEXTURE: f32 = 0.45;
    /// Spectral centroid that maps to brightness 0.
    pub const DARK_CENTROID_HZ: f32 = 400.0;
    /// Spectral centroid that maps to brightness 1.
    pub const BRIGHT_CENTROID_HZ: f32 = 3_000.0;
    /// Sub band within this many dB of the bass band picks a sub bass.
    pub const SUB_BASS_MARGIN_DB: f32 = 6.0;

    /// Tempo outside a genre's range loses one point per this many BPM.
    pub const GENRE_TEMPO_FALLOFF_BPM: f32 = 20.0;
    /// Bonus for a genre that matches a drum or texture trait.
    pub const GENRE_TRAIT_BONUS: f32 = 0.5;
    /// Swing that reads as a swung genre.
    pub const SWUNG: f32 = 0.3;
    /// Hat steps at or above `MIN_HIT` that read as busy hats.
    pub const BUSY_HAT_STEPS: usize = 10;
    /// Onsets per second under which a sustained song reads as ambient.
    pub const CALM_ONSET_RATE: f32 = 2.0;
}

/// Plan building.
pub mod plan {
    /// Ticks per sixteenth step.
    pub const TICKS_PER_STEP: u64 = 24;
    /// Velocity scale at section energy 0; energy 1 plays at full velocity.
    pub const ENERGY_VELOCITY_FLOOR: f32 = 0.7;
    /// Mixer fader of each part, linear.
    pub const KICK_VOLUME: f32 = 0.85;
    /// Snare or clap fader.
    pub const SNARE_VOLUME: f32 = 0.7;
    /// Hat fader.
    pub const HATS_VOLUME: f32 = 0.5;
    /// Bass fader.
    pub const BASS_VOLUME: f32 = 0.75;
    /// Chords fader.
    pub const CHORDS_VOLUME: f32 = 0.55;
    /// Lead fader.
    pub const LEAD_VOLUME: f32 = 0.5;
    /// Lead motif lowest key, above the chords.
    pub const LEAD_LOW: u8 = 67;
    /// Lead motif highest key.
    pub const LEAD_HIGH: u8 = 84;
    /// Name of the playlist track that holds the arrangement.
    pub const ARRANGEMENT_TRACK: &str = "Reference arrangement";
    /// Seed salt per section group, so groups get their own variations.
    pub const GROUP_SEED_SALT: u64 = 0x9E37_79B9_7F4A_7C15;

    /// Sample rate of the loudness measurement render.
    pub const MEASURE_SAMPLE_RATE: u32 = 22_050;
    /// Loudness the master aims for when the reference has none.
    pub const DEFAULT_TARGET_LUFS: f32 = -14.0;
    /// Limiter ceiling in dBFS.
    pub const LIMITER_CEILING_DBFS: f64 = -1.0;
    /// Most limiter gain the plan adds, in dB.
    pub const LIMITER_MAX_GAIN_DB: f32 = 12.0;
    /// Master EQ peak bands and their centre frequencies, by band name.
    pub const MASTER_EQ_PEAKS: [(&str, f64); 3] =
        [("Peak 1", 350.0), ("Peak 2", 1_000.0), ("Peak 3", 3_500.0)];
    /// Suffix of an EQ band's frequency parameter.
    pub const EQ_FREQ_SUFFIX: &str = " freq";
    /// Suffix of an EQ band's gain parameter.
    pub const EQ_GAIN_SUFFIX: &str = " gain";
    /// Suffix of an EQ band's switch parameter.
    pub const EQ_ON_SUFFIX: &str = " on";
    /// Low shelf band name.
    pub const EQ_LOW_SHELF: &str = "Low shelf";
    /// High shelf band name.
    pub const EQ_HIGH_SHELF: &str = "High shelf";
    /// Plain value of a switch that is on.
    pub const TOGGLE_ON: f64 = 1.0;

    /// Kick key when the preset suggests none (General MIDI).
    pub const KICK_KEY: u8 = 36;
    /// Snare key when the preset suggests none.
    pub const SNARE_KEY: u8 = 38;
    /// Clap key on a drum kit.
    pub const CLAP_KEY: u8 = 39;
    /// Closed hat key when the preset suggests none.
    pub const HAT_KEY: u8 = 42;
    /// Open hat key on a drum kit.
    pub const OPEN_HAT_KEY: u8 = 46;
    /// Rim key on a drum kit, for loose-mode percussion.
    pub const RIM_KEY: u8 = 37;
    /// Shortest groove that gets fills in loose mode, in bars.
    pub const FILL_MIN_BARS: u32 = 4;
}

/// Comparison.
pub mod compare {
    /// Sample rate of the comparison render. The beat tracker drifts at
    /// lower rates.
    pub const RENDER_SAMPLE_RATE: u32 = 44_100;
    /// File name of the comparison render inside its temporary folder.
    pub const RENDER_FILE: &str = "compare.wav";

    /// Weight of each dimension; they sum to 100.
    pub const WEIGHT_TEMPO: f32 = 15.0;
    /// Key weight.
    pub const WEIGHT_KEY: f32 = 15.0;
    /// Chord loop weight.
    pub const WEIGHT_CHORDS: f32 = 20.0;
    /// Drum grid weight.
    pub const WEIGHT_DRUMS: f32 = 15.0;
    /// Section energy curve weight.
    pub const WEIGHT_ENERGY: f32 = 10.0;
    /// Band balance weight.
    pub const WEIGHT_BANDS: f32 = 10.0;
    /// Loudness weight.
    pub const WEIGHT_LOUDNESS: f32 = 10.0;
    /// Width weight.
    pub const WEIGHT_WIDTH: f32 = 5.0;

    /// Tempo error that still scores full.
    pub const TEMPO_EXACT_BPM: f32 = 0.5;
    /// Tempo error that scores zero.
    pub const TEMPO_ZERO_BPM: f32 = 8.0;
    /// Key score of the relative major or minor.
    pub const RELATIVE_KEY_SCORE: f32 = 0.6;
    /// Key score of the same tonic in the other mode.
    pub const PARALLEL_KEY_SCORE: f32 = 0.3;
    /// Mean absolute grid difference that scores zero.
    pub const DRUM_ZERO_DISTANCE: f32 = 0.5;
    /// Points the energy curves are resampled to.
    pub const ENERGY_POINTS: usize = 64;
    /// Mean band difference that scores zero, in dB.
    pub const BANDS_ZERO_DB: f32 = 12.0;
    /// Loudness difference that scores zero, in LU.
    pub const LOUDNESS_ZERO_LU: f32 = 12.0;
    /// Width difference that scores zero.
    pub const WIDTH_ZERO: f32 = 0.3;

    /// Band difference that earns an EQ suggestion, in dB.
    pub const BAND_SUGGEST_DB: f32 = 2.0;
    /// Largest EQ change one suggestion makes, in dB.
    pub const BAND_SUGGEST_MAX_DB: f32 = 6.0;
    /// Loudness difference that earns a limiter suggestion, in LU.
    pub const LOUDNESS_SUGGEST_LU: f32 = 1.5;
    /// Width difference that earns a stereo suggestion.
    pub const WIDTH_SUGGEST: f32 = 0.08;
    /// Dimension score under which a rebuild is suggested.
    pub const REBUILD_BELOW: f32 = 0.6;
}
