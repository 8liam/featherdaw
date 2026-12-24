//! Limits, defaults and default names shared by every crate.

use crate::color::Rgb;
use crate::project::{PanelGeometry, PanelKind};
use crate::time::Tick;

/// Ticks per quarter note (FL's default timebase).
pub const PPQ: u32 = 96;
/// Step sequencer steps in one beat.
pub const STEPS_PER_BEAT: u32 = 4;
/// Steps shown for a new pattern.
pub const DEFAULT_PATTERN_STEPS: u32 = 16;
/// Quarter notes in a whole note, used to size beats from a time signature.
pub const QUARTERS_PER_WHOLE: u32 = 4;
/// Most channels in the channel rack.
pub const MAX_CHANNELS: usize = 128;
/// Master plus the inserts.
pub const MAX_MIXER_TRACKS: usize = 33;
/// Effect slots on one mixer track (FL has 10 per insert).
pub const MAX_EFFECT_SLOTS: usize = 10;
/// Processor instances the engine can hold: one instrument per channel plus
/// every effect slot.
pub const MAX_PROCESSORS: usize = MAX_CHANNELS + MAX_MIXER_TRACKS * MAX_EFFECT_SLOTS;
/// Sends on one mixer track: one per other track.
pub const MAX_MIXER_SENDS: usize = MAX_MIXER_TRACKS - 1;
/// Loudest linear gain of a mixer send, about +6 dB like the fader.
pub const MIXER_SEND_LEVEL_MAX: f32 = 2.0;
/// Linear gain of a new mixer send.
pub const DEFAULT_MIXER_SEND_LEVEL: f32 = 1.0;
/// Narrowest stereo separation of a mixer track: the side signal is gone (mono).
pub const STEREO_SEPARATION_MIN: f32 = -1.0;
/// Widest stereo separation of a mixer track: the side signal is doubled.
pub const STEREO_SEPARATION_MAX: f32 = 1.0;
/// Stereo separation that leaves the image unchanged.
pub const DEFAULT_STEREO_SEPARATION: f32 = 0.0;
/// Wet share of a new effect slot.
pub const DEFAULT_EFFECT_MIX: f32 = 1.0;
/// Automated or linked value from which an effect slot's switch is on.
pub const EFFECT_SWITCH_ON: f64 = 0.5;
/// Most sampler voices sounding at once.
pub const MAX_VOICES: usize = 128;
/// Slowest tempo (FL range).
pub const TEMPO_MIN: f64 = 10.0;
/// Fastest tempo (FL range).
pub const TEMPO_MAX: f64 = 522.0;
/// Tempo of a new project.
pub const DEFAULT_TEMPO: f64 = 130.0;
/// Beats per bar of a new project.
pub const DEFAULT_NUMERATOR: u8 = 4;
/// Beat unit of a new project.
pub const DEFAULT_DENOMINATOR: u8 = 4;
/// Most beats in a bar.
pub const TIME_SIGNATURE_NUMERATOR_MAX: u8 = 32;
/// Shortest beat unit (a 32nd note). Beat units are powers of two.
pub const TIME_SIGNATURE_DENOMINATOR_MAX: u8 = 32;
/// Most swing. At this amount an off-beat step plays `SWING_MAX_DELAY` of a
/// step late. FL's own curve was not checked against a source.
pub const SWING_MAX: f32 = 1.0;
/// Share of one step that full swing delays an off-beat step by.
pub const SWING_MAX_DELAY: f32 = 0.5;
/// Share of the global swing a new channel follows (FL's channel Swing mix).
pub const DEFAULT_SWING_MIX: f32 = 1.0;
/// Loudest linear gain of a channel (about +2 dB).
pub const CHANNEL_VOLUME_MAX: f32 = 1.25;
/// Linear gain of a new channel.
pub const DEFAULT_CHANNEL_VOLUME: f32 = 1.0;
/// Linear gain of a new mixer track.
pub const DEFAULT_MIXER_VOLUME: f32 = 1.0;
/// Highest MIDI key.
pub const MIDI_KEY_MAX: u8 = 127;
/// Highest MIDI data byte, such as a controller number or value.
pub const MIDI_DATA_MAX: u8 = 127;
/// Number of MIDI channels.
pub const MIDI_CHANNELS: u8 = 16;
/// Highest 14-bit pitch bend value.
pub const PITCH_BEND_MAX: u16 = 16_383;
/// Share of a link's range one relative encoder tick moves.
pub const LINK_RELATIVE_STEP: f64 = 1.0 / 128.0;
/// How near, as a share of the range, a soft takeover control must come to
/// the value before it moves it.
pub const LINK_PICKUP_TOLERANCE: f64 = 0.02;
/// Base of the log mapping formula: higher bends harder.
pub const LINK_LOG_BASE: f64 = 10.0;
/// Low four bits of a MIDI status byte: the channel.
pub const MIDI_CHANNEL_MASK: u8 = 0x0f;
/// Status of a note off, before the channel.
pub const MIDI_STATUS_NOTE_OFF: u8 = 0x80;
/// Status of a note on, before the channel.
pub const MIDI_STATUS_NOTE_ON: u8 = 0x90;
/// Status of a control change, before the channel.
pub const MIDI_STATUS_CC: u8 = 0xb0;
/// Status of a pitch bend, before the channel.
pub const MIDI_STATUS_PITCH_BEND: u8 = 0xe0;
/// Appended to the name of a cloned channel.
pub const CLONED_CHANNEL_SUFFIX: &str = " copy";
/// MIDI key at which a sample plays at its own pitch.
pub const DEFAULT_ROOT_KEY: u8 = 60;
/// Highest cut group number; 0 means no group.
pub const CUT_GROUP_MAX: u8 = 99;
/// Portamento glide time of a new channel, in milliseconds.
pub const DEFAULT_SLIDE_MS: f32 = 100.0;
/// Longest portamento glide, in milliseconds.
pub const SLIDE_MS_MAX: f32 = 5_000.0;
/// Most octaves an arpeggio spans.
pub const ARP_RANGE_MAX: u8 = 4;
/// Arpeggio step of a new channel in ticks: one sixteenth.
pub const DEFAULT_ARP_TIME_TICKS: u32 = PPQ / 4;
/// Shortest arpeggio step in ticks: a 1/128 note.
pub const ARP_TIME_MIN_TICKS: u32 = PPQ / 32;
/// Longest arpeggio step in ticks: one 4/4 bar.
pub const ARP_TIME_MAX_TICKS: u32 = PPQ * 4;
/// Arpeggio gate of a new channel.
pub const DEFAULT_ARP_GATE: f32 = 0.5;
/// Shortest arpeggio gate.
pub const ARP_GATE_MIN: f32 = 0.05;
/// Longest arpeggio gate: a note lasts the whole step.
pub const ARP_GATE_MAX: f32 = 1.0;
/// Most times an arpeggio key repeats.
pub const ARP_REPEAT_MAX: u8 = 16;
/// Most child channels a layer channel plays.
pub const MAX_LAYER_CHILDREN: usize = 32;
/// Most pieces the clip menu's "Chop" makes of one clip.
pub const MAX_CHOP_PIECES: u64 = 512;
/// Note-off velocity of a new note (FL's default release).
pub const DEFAULT_NOTE_RELEASE: f32 = 0.5;
/// Mod X and Mod Y of a new note (centered).
pub const DEFAULT_NOTE_MOD: f32 = 0.5;
/// Furthest a note's fine pitch goes either way, in cents (FL's range).
pub const NOTE_FINE_PITCH_MAX: f32 = 120.0;
/// Fine pitch of a note that plays in tune.
pub const DEFAULT_NOTE_FINE_PITCH: f32 = 0.0;
/// Furthest a note's bend curve goes either way, in semitones (the most an
/// MPE controller can ask for).
pub const NOTE_BEND_MAX: f32 = 96.0;
/// Most points in one note curve.
pub const NOTE_CURVE_POINTS_MAX: usize = 512;
/// Semitones a recorded bend may stray from what was played, to need fewer
/// points. Two cents is below what the ear tells apart.
pub const CURVE_TOLERANCE_BEND: f32 = 0.02;
/// The same for recorded pressure and timbre, just over one MIDI step.
pub const CURVE_TOLERANCE_UNIT: f32 = 0.01;
/// A controller silent for longer than this many ticks was resting, so the
/// recorded curve holds instead of ramping.
pub const CURVE_HOLD_TICKS: u64 = 6;
/// Most member channels an MPE zone has.
pub const MPE_MEMBERS_MAX: u8 = 15;
/// Semitones a full MPE member channel bend moves a note, unless the
/// controller says otherwise.
pub const MPE_BEND_RANGE_DEFAULT: u8 = 48;
/// Widest MPE member channel bend range.
pub const MPE_BEND_RANGE_MAX: u8 = 96;
/// Velocity an accented note adds, clamped to 1.
pub const ACCENT_VELOCITY_BOOST: f32 = 0.25;
/// Longest channel loop in steps (FL's longest pattern).
pub const MAX_LOOP_STEPS: u32 = 512;
/// Longest channel filter group name, in characters.
pub const MAX_CHANNEL_GROUP_CHARS: usize = 32;
/// Share of steps a step randomize turns on when none is given.
pub const DEFAULT_RANDOM_STEP_DENSITY: f32 = 0.5;
/// Note color groups (FL has 16, one per MIDI channel).
pub const NOTE_COLOR_GROUPS: u8 = 16;
/// Version written into project files.
pub const PROJECT_FORMAT_VERSION: u32 = 4;
/// Playlist tracks in a new project.
pub const DEFAULT_PLAYLIST_TRACKS: usize = 16;
/// Scene rows of the launch grid.
pub const MAX_LAUNCH_SCENES: u8 = 8;
/// Most playlist tracks that play launched clips at once.
pub const MAX_LAUNCH_LANES: usize = 32;
/// Finished launches the engine state keeps for the recorder.
pub const LAUNCH_LOG_SLOTS: usize = 64;

/// Channel names of FL's default template.
pub const DEFAULT_CHANNEL_NAMES: [&str; 4] = ["Kick", "Clap", "Hat", "Snare"];
/// Name of a new project.
pub const DEFAULT_PROJECT_NAME: &str = "Untitled";
/// Prefix of numbered pattern names.
pub const PATTERN_NAME_PREFIX: &str = "Pattern";
/// Prefix of numbered playlist track names.
pub const PLAYLIST_TRACK_NAME_PREFIX: &str = "Track";
/// Name of a new time marker, followed by its number.
pub const MARKER_NAME_PREFIX: &str = "Marker";
/// Joins a source name to its copy number when a clip is made unique, as in
/// "Pattern 1 #2".
pub const UNIQUE_NAME_SEPARATOR: &str = " #";
/// The first copy number a unique source gets.
pub const FIRST_UNIQUE_NUMBER: usize = 2;
/// Name of mixer track zero.
pub const MASTER_TRACK_NAME: &str = "Master";
/// Prefix of numbered insert names.
pub const INSERT_NAME_PREFIX: &str = "Insert";

/// Folder next to the project file that rendered clips go into.
pub const RENDERED_DIR: &str = "Rendered";

/// Color of a new channel.
pub const DEFAULT_CHANNEL_COLOR: Rgb = Rgb(0x5f686d);
/// Color of a new pattern.
pub const DEFAULT_PATTERN_COLOR: Rgb = Rgb(0x6a9c7a);
/// Color of a new playlist track.
pub const DEFAULT_PLAYLIST_TRACK_COLOR: Rgb = Rgb(0x485056);
/// Color of a new mixer track.
pub const DEFAULT_MIXER_TRACK_COLOR: Rgb = Rgb(0x485056);

/// Panel geometry of a new project, in pixels from the corner of the area
/// right of the browser. The rack sits bottom left, the piano roll right of it
/// and the mixer along the bottom, all inside a 1440x900 window.
pub const DEFAULT_PANELS: [PanelGeometry; 8] = [
    panel(PanelKind::Playlist, [0.0, 0.0, 1230.0, 816.0], true),
    panel(PanelKind::ChannelRack, [12.0, 532.0, 530.0, 254.0], true),
    panel(PanelKind::PianoRoll, [546.0, 60.0, 676.0, 620.0], false),
    panel(PanelKind::Mixer, [12.0, 376.0, 1206.0, 428.0], false),
    panel(
        PanelKind::Browser,
        [0.0, 0.0, DEFAULT_BROWSER_WIDTH, 816.0],
        true,
    ),
    panel(PanelKind::AudioEditor, [240.0, 140.0, 900.0, 420.0], false),
    panel(PanelKind::Performance, [120.0, 100.0, 900.0, 460.0], false),
    panel(PanelKind::PitchEditor, [160.0, 110.0, 980.0, 540.0], false),
];

const fn panel(kind: PanelKind, rect: [f32; 4], visible: bool) -> PanelGeometry {
    let [x, y, width, height] = rect;
    PanelGeometry {
        kind,
        x,
        y,
        width,
        height,
        visible,
    }
}

/// Sample rate requested from the audio device by default.
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;
/// Audio buffer size requested by default.
pub const DEFAULT_BUFFER_FRAMES: u32 = 256;
/// Browser width of a fresh install, in pixels.
pub const DEFAULT_BROWSER_WIDTH: f32 = 210.0;

/// Seconds in one minute, for tempo math.
pub const SECONDS_PER_MINUTE: f64 = 60.0;
/// Half-step snap positions in one step.
pub const HALF_STEPS_PER_STEP: u64 = 2;
/// Quarter-step snap positions in one step.
pub const QUARTER_STEPS_PER_STEP: u64 = 4;
/// A position this far into a grid cell (1 / divisor) rounds up to the next line.
pub const SNAP_MIDPOINT_DIVISOR: u64 = 2;

/// Leading character of a color string.
pub const COLOR_PREFIX: char = '#';
/// Hex digits after the prefix of a color string.
pub const COLOR_HEX_DIGITS: usize = 6;
/// Number base of a color string.
pub const COLOR_HEX_RADIX: u32 = 16;
/// Bits of a color that hold red, green and blue.
pub const COLOR_RGB_MASK: u32 = 0x00ff_ffff;

/// The single-curve exponent at full tension: tension 1.0 raises the
/// segment position to this power, tension -1.0 to its inverse.
pub const AUTOMATION_TENSION_EXPONENT: f64 = 8.0;
/// Steps of a stairs segment at tension -1.0.
pub const AUTOMATION_STAIRS_MIN: u32 = 2;
/// Steps of a stairs segment at tension 1.0.
pub const AUTOMATION_STAIRS_MAX: u32 = 16;
/// Shortest LFO fill cycle, in ticks, so every half cycle spans a tick.
pub const AUTOMATION_LFO_MIN_PERIOD: f64 = 2.0;
/// Most cycles one LFO fill draws.
pub const AUTOMATION_LFO_MAX_CYCLES: f64 = 1024.0;
/// Slack, as a share of a segment, when finding which stairs or pulse step
/// a position falls in, so a position read exactly at a step edge lands on
/// the new step despite rounding.
pub const AUTOMATION_EDGE_EPSILON: f64 = 1e-9;
/// Channel pitch automation spans this many semitones each way.
pub const CHANNEL_PITCH_RANGE: f64 = 12.0;
/// Tempo at envelope value 0.0. FL uses the same range by default.
pub const TEMPO_AUTOMATION_MIN: f64 = 60.0;
/// Tempo at envelope value 1.0.
pub const TEMPO_AUTOMATION_MAX: f64 = 180.0;
/// Spacing of the samples `TempoMap` takes of a tempo automation lane.
pub const TEMPO_MAP_STEP_TICKS: u64 = 4;
/// Color of new automation clips.
pub const DEFAULT_AUTOMATION_COLOR: Rgb = Rgb(0x9c6ad0);
/// Most automation envelopes the engine plays at once.
pub const MAX_AUTOMATION_LANES: usize = 256;
/// Largest envelope-value error a thinned recorded point may leave out.
pub const RECORDED_AUTOMATION_TOLERANCE: f32 = 0.005;
/// Closest two kept recorded automation points may be, in ticks.
pub const RECORDED_AUTOMATION_MIN_SPACING: Tick = Tick(2);

/// Most mixer tracks that monitor live input at once.
pub const MAX_MONITOR_ROUTES: usize = MAX_MIXER_TRACKS;
/// Most interleaved channels a live input source may have.
pub const MAX_MONITOR_CHANNELS: usize = 32;
/// Blocks of live input allowed to queue before older input is dropped,
/// which keeps monitoring latency low.
pub const MONITOR_MAX_QUEUED_BLOCKS: usize = 2;

/// Most peak controllers a project holds.
pub const MAX_PEAK_CONTROLLERS: usize = 32;
/// Most targets one peak controller drives.
pub const MAX_PEAK_CONTROLLER_TARGETS: usize = 16;
/// Name prefix of new peak controllers, followed by a number.
pub const PEAK_CONTROLLER_NAME: &str = "Peak Controller";
/// Peak controller base in silence, as a knob position.
pub const DEFAULT_PEAK_BASE: f32 = 0.0;
/// Peak controller depth: a full-scale level reaches the top.
pub const DEFAULT_PEAK_VOLUME: f32 = 1.0;
/// Peak controller depth range; negative values duck.
pub const PEAK_VOLUME_RANGE: (f32, f32) = (-1.0, 1.0);
/// Peak controller curve bend range; 0.0 is linear.
pub const PEAK_TENSION_RANGE: (f32, f32) = (-1.0, 1.0);
/// Peak controller follower rise time, in milliseconds.
pub const DEFAULT_PEAK_ATTACK_MS: f32 = 5.0;
/// Peak controller follower fall time, in milliseconds.
pub const DEFAULT_PEAK_RELEASE_MS: f32 = 150.0;
/// Range of the peak controller attack and release times, in milliseconds.
pub const PEAK_TIME_RANGE_MS: (f32, f32) = (0.0, 5_000.0);

/// Name prefixes of new internal controllers by kind, followed by a number.
pub const ENVELOPE_CONTROLLER_NAME: &str = "Envelope Controller";
/// See `ENVELOPE_CONTROLLER_NAME`.
pub const KEYBOARD_CONTROLLER_NAME: &str = "Keyboard Controller";
/// See `ENVELOPE_CONTROLLER_NAME`.
pub const FORMULA_CONTROLLER_NAME: &str = "Formula Controller";
/// See `ENVELOPE_CONTROLLER_NAME`.
pub const XY_CONTROLLER_NAME: &str = "X-Y Controller";
/// Range of a controller LFO's free-running speed, in cycles per second.
pub const LFO_SPEED_RANGE_HZ: (f32, f32) = (0.01, 40.0);
/// Free-running LFO speed of a new controller.
pub const DEFAULT_LFO_SPEED_HZ: f32 = 1.0;
/// Range of a tempo-synced LFO's cycle length, in beats.
pub const LFO_SYNC_RANGE_BEATS: (f32, f32) = (1.0 / 16.0, 64.0);
/// Range of a controller LFO's depth; 0.0 is off, negative inverts it.
pub const LFO_AMOUNT_RANGE: (f32, f32) = (-1.0, 1.0);
/// Range of a target link's min, max and curve.
pub const LINK_VALUE_RANGE: (f32, f32) = (0.0, 1.0);
/// Range of a target link's curve bend; 0.0 is linear.
pub const LINK_CURVE_RANGE: (f32, f32) = (-1.0, 1.0);
/// Most points of an envelope controller's drawn envelope.
pub const MAX_ENVELOPE_CONTROLLER_POINTS: usize = 64;
/// Longest drawn envelope of an envelope controller, in ticks.
pub const MAX_ENVELOPE_CONTROLLER_TICKS: u64 = PPQ as u64 * 64;
/// Longest formula controller expression, in bytes.
pub const MAX_FORMULA_BYTES: usize = 256;
/// Most operations a compiled formula holds.
pub const MAX_FORMULA_OPS: usize = 128;
/// Deepest value stack a formula may need.
pub const MAX_FORMULA_STACK: usize = 16;
/// Deepest bracket and function nesting a formula may use.
pub const MAX_FORMULA_NESTING: usize = 32;
/// Expression of a new formula controller: a sine at one cycle per beat.
pub const DEFAULT_FORMULA: &str = "0.5 + 0.5 * sin(beat * 2 * pi)";
/// Knob position of a new X-Y controller's axes and formula inputs.
pub const DEFAULT_CONTROLLER_KNOB: f32 = 0.5;

/// Undo labels, one per edit variant.
pub mod labels {
    /// Add a channel.
    pub const ADD_CHANNEL: &str = "Add channel";
    /// Delete a channel.
    pub const REMOVE_CHANNEL: &str = "Delete channel";
    /// Reorder a channel.
    pub const MOVE_CHANNEL: &str = "Move channel";
    /// Change a channel setting.
    pub const SET_CHANNEL: &str = "Change channel";
    /// Add a pattern.
    pub const ADD_PATTERN: &str = "Add pattern";
    /// Delete a pattern.
    pub const REMOVE_PATTERN: &str = "Delete pattern";
    /// Reorder a pattern.
    pub const MOVE_PATTERN: &str = "Move pattern";
    /// Change a pattern setting.
    pub const SET_PATTERN: &str = "Change pattern";
    /// Add notes.
    pub const ADD_NOTES: &str = "Add notes";
    /// Delete notes.
    pub const REMOVE_NOTES: &str = "Delete notes";
    /// Edit notes.
    pub const REPLACE_NOTES: &str = "Edit notes";
    /// Add a playlist track.
    pub const ADD_PLAYLIST_TRACK: &str = "Add track";
    /// Delete a playlist track.
    pub const REMOVE_PLAYLIST_TRACK: &str = "Delete track";
    /// Change a playlist track setting.
    pub const SET_PLAYLIST_TRACK: &str = "Change track";
    /// Add clips.
    pub const ADD_CLIPS: &str = "Add clips";
    /// Delete clips.
    pub const REMOVE_CLIPS: &str = "Delete clips";
    /// Edit clips.
    pub const REPLACE_CLIPS: &str = "Edit clips";
    /// Add a time marker.
    pub const ADD_MARKER: &str = "Add marker";
    /// Delete a time marker.
    pub const REMOVE_MARKER: &str = "Delete marker";
    /// Rename or move a time marker.
    pub const SET_MARKER: &str = "Change marker";
    /// Set or clear the timeline selection.
    pub const SET_LOOP_REGION: &str = "Change time selection";
    /// Fill, change or clear a launch slot.
    pub const SET_LAUNCH_SLOT: &str = "Change launch slot";
    /// Change performance mode or its launch grid.
    pub const SET_PERFORMANCE: &str = "Change performance mode";
    /// Write launched clips into the playlist.
    pub const RECORD_LAUNCHES: &str = "Record launches";
    /// Recording loop passes as takes.
    pub const ADD_TAKE_GROUP: &str = "Record takes";
    /// Deleting a take group.
    pub const REMOVE_TAKE_GROUP: &str = "Delete takes";
    /// Choosing the active take.
    pub const SELECT_TAKE: &str = "Choose take";
    /// Copy clip sources so the clips no longer share them.
    pub const MAKE_UNIQUE: &str = "Make unique";
    /// Change a mixer setting.
    pub const SET_MIXER_TRACK: &str = "Change mixer";
    /// Change a mixer track's sends.
    pub const SET_MIXER_SENDS: &str = "Change sends";
    /// Change the tempo.
    pub const SET_TEMPO: &str = "Change tempo";
    /// Change the time signature.
    pub const SET_TIME_SIGNATURE: &str = "Change time signature";
    /// Change the MPE input setting.
    pub const SET_MPE: &str = "Change MPE input";
    /// Change the channel rack swing.
    pub const SET_SWING: &str = "Change swing";
    /// Change the controller links.
    pub const SET_CONTROLLER_LINKS: &str = "Link controller";
    /// Change the project info.
    pub const SET_PROJECT_INFO: &str = "Change project info";
    /// Add a sample to the project.
    pub const ADD_SAMPLE: &str = "Add sample";
    /// Remove a sample from the project.
    pub const REMOVE_SAMPLE: &str = "Remove sample";
    /// Add an effect to a mixer track.
    pub const ADD_EFFECT: &str = "Add effect";
    /// Remove an effect from a mixer track.
    pub const REMOVE_EFFECT: &str = "Remove effect";
    /// Reorder an effect.
    pub const MOVE_EFFECT: &str = "Move effect";
    /// Change an effect slot setting.
    pub const SET_EFFECT: &str = "Change effect";
    /// Change a plugin parameter.
    pub const SET_PROCESSOR_PARAM: &str = "Change parameter";
    /// Replace a plugin or its state.
    pub const SET_PROCESSOR: &str = "Change plugin";
    /// Run a plugin in or out of the sandbox.
    pub const SET_PROCESSOR_SANDBOX: &str = "Change plugin sandbox";
    /// Add an automation clip.
    pub const ADD_AUTOMATION: &str = "Add automation clip";
    /// Delete an automation envelope and its clips.
    pub const REMOVE_AUTOMATION: &str = "Delete automation clip";
    /// Edit an automation envelope.
    pub const SET_AUTOMATION: &str = "Edit automation";
    /// Add a peak controller.
    pub const ADD_CONTROLLER: &str = "Add peak controller";
    /// Delete a peak controller.
    pub const REMOVE_CONTROLLER: &str = "Delete peak controller";
    /// Change a peak controller setting or its links.
    pub const SET_CONTROLLER: &str = "Change peak controller";
    /// Move or resize a panel.
    pub const SET_PANEL_LAYOUT: &str = "Change panel layout";
    /// Change the pitch editor notes of a clip.
    pub const SET_PITCH_EDIT: &str = "Edit pitch";
}
/// Glide between touching pitch editor notes when none is set, in
/// milliseconds.
pub const PITCH_TRANSITION_MS_DEFAULT: f32 = 40.0;
/// Keys in an octave.
pub const KEYS_PER_OCTAVE: u8 = 12;
/// Most pieces a note transform makes of one note (chop) or one chord (arpeggiate).
pub const MAX_NOTE_PIECES: u64 = 256;
/// Most octaves a note arpeggio spans.
pub const NOTE_ARP_OCTAVES_MAX: u8 = 4;
/// Upper bound of a percent setting (strength, swing, gate).
pub const PERCENT_MAX: u8 = 100;
