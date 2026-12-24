//! One tool per project command: song, channels, patterns, playlist, mixer,
//! effects and automation.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use studio_control::{
    CatalogQuery, Command, ParamView, ProcessorKindSpec, ProcessorOwner, RequestPayload, Response,
};

use super::registry::{Effect, ToolRegistry, ToolResult};
use super::variant::{VariantSpec, add_variants, run};
use crate::backend::Studio;
use crate::config::{PARAM_NAMES_LISTED, SET_PARAMS_UNDO_LABEL};
use crate::error::ToolError;

const BUILD: &[VariantSpec] = &[
    (
        "set_tempo",
        "set_tempo",
        "Set the song tempo, 10 to 522 beats per minute.",
        Effect::Edit,
    ),
    (
        "set_time_signature",
        "set_time_signature",
        "Set beats per bar (numerator, 1 to 32) and the beat unit (denominator, a power of two up to \
         32). project_info then reports the new ticks_per_bar.",
        Effect::Edit,
    ),
    (
        "add_sampler_channel",
        "add_sampler_channel",
        "Add a channel that plays an audio file from the user's library. The path must come from \
         search_samples or browse_library. Returns the new channel id.",
        Effect::Edit,
    ),
    (
        "add_instrument_channel",
        "add_instrument_channel",
        "Add a channel played by an instrument, built-in or hosted plugin; processor ids come from \
         list_processors with kind instrument. Give preset (a factory id from list_presets for the \
         same processor, or the same object load_preset takes) to start from that sound; without it the channel plays default \
         parameters. Returns the new channel id.",
        Effect::Edit,
    ),
    (
        "add_layer_channel",
        "add_layer_channel",
        "Add a layer channel (FL's Layer): it plays each note on its children and makes no sound \
         of its own. children are existing channel ids that are not layers; each child keeps its \
         own voice rules; set cut, mono, porta and arp on the children, not the layer. Returns the \
         new channel id.",
        Effect::Edit,
    ),
    (
        "set_channel",
        "set_channel",
        "Change one channel setting: name, color, volume (0 to 1.25), pan (-1 to 1), muted, \
         mixer_track (0 is master, inserts 1 to 32), sample (absolute library path; sampler, openstudio.sampler and openstudio.grain channels), \
         root_key (0 to 127), atlas_layer (Atlas channels only: {layer: 0-3, patch: {kind: \
         builtin, name} | {kind: file, path: .sfz/.sf2 from browse_library, preset} | null}), \
         prism_wavetable (Prism or Wavetable: {oscillator: a|b|both, file: absolute library \
         audio path, 2048-sample frames or one cycle, also plays it | null}), \
         cut and cut_by (cut groups 0-99, 0 is none: a note on a channel with cut N releases \
         every channel with cut_by N, e.g. open and closed hats both cut 1, cut_by 1), cut_itself (FL's Cut itself: \
         true puts cut and cut_by on a free shared group so each note silences the channel's \
         earlier notes; false clears them), mono, \
         porta and slide_ms (0-5000; glide on samplers, Thump and Synth), swing_mix (0-1, share of the \
         global swing), time_shift (0-1 step late), arp ({direction: \
         off|up|down|up_down|sticky|random, range: 1-4 octaves, time_ticks: 3-384 (24 is a \
         sixteenth), gate: 0.05-1, repeat: 1-16, chord: off|major|minor|major7|minor7|power}; \
         fields left out keep their value), note_target (instrument channels only: a mixer track \
         whose note-reading effects, such as a pitch corrector with target midi, also get the \
         channel's notes; null stops; mute the channel to hear only the corrected voice), \
         layer_children (layer channels only), loop_steps (1-512 steps looped in every pattern, \
         for polyrhythms; null follows the pattern), loop_bars or loop_beats (the same in \
         bars or beats) or group (rack filter group; null unsorted). \
         project_snapshot lists each Atlas layer's patch, each oscillator's wavetable and each channel's voice rules.",
        Effect::Edit,
    ),
    (
        "delete_channel",
        "delete_channel",
        "Delete a channel with its notes in every pattern and its audio clips. Other ids stay the same.",
        Effect::Destructive,
    ),
    (
        "create_pattern",
        "create_pattern",
        "Create an empty pattern. Give length_steps (16 per 4/4 bar) for a fixed length and index \
         to insert it before an existing pattern instead of at the end. Returns the pattern id.",
        Effect::Edit,
    ),
    (
        "move_pattern",
        "move_pattern",
        "Move a pattern to another position in the pattern list; 0 is first.",
        Effect::Edit,
    ),
    (
        "set_pattern",
        "set_pattern",
        "Rename, recolor or set length_steps of a pattern (16 steps per 4/4 bar; null makes the \
         length follow the notes).",
        Effect::Edit,
    ),
    (
        "transpose_pattern",
        "transpose_pattern",
        "Move every note of a pattern by semitones, clamped to 0-127.",
        Effect::Edit,
    ),
    (
        "delete_pattern",
        "delete_pattern",
        "Delete a pattern with its playlist clips.",
        Effect::Destructive,
    ),
    (
        "set_steps",
        "set_steps",
        "Turn step-sequencer steps on or off for one channel from step 0. A step is a one-step \
         note at the channel's root key; step n starts at tick n * 24 from the pattern start. For \
         per-step velocities use write_drum_groove or write_notes.",
        Effect::Edit,
    ),
    (
        "write_notes",
        "write_notes",
        "Write piano-roll notes for one channel in a pattern. The notes array of chord_progression, \
         voice_chords, bassline, arpeggio, motif and drum_groove lanes can be passed unchanged. \
         Note starts are ticks from the pattern start, not the song. mode replace_lane clears the \
         lane first; add (default) keeps it.",
        Effect::Edit,
    ),
    (
        "clear_notes",
        "clear_notes",
        "Delete all notes of a channel in a pattern, the notes starting in a tick range (from the \
         pattern start), or notes by id (from get_pattern).",
        Effect::Destructive,
    ),
    (
        "transform_notes",
        "transform_notes",
        "Run a piano roll tool on a lane's notes as one undo step. Times in ticks (24 per step). \
         selection picks notes; where narrows them: keys and velocity as [low, high], parity odd \
         or even starts. tool.kind: quantize (grid, parts start|end|length|start_end, strength \
         and swing percent); humanize (largest random timing, velocity 0-1, pan 0-1, fine_pitch \
         cents, seed); chop (lengths cycled: [24] chops to steps, [72,72,48] is 3-3-2); glue \
         (merge touching notes per key); strum (each chord's last note starts time later; \
         tension -1 to 1 curves it, velocity -1 to 1 scales the last note); arpeggiate (chord \
         keys in turn every step until the chord ends; gate percent, octaves 1-4); legato; flip \
         (axis time or pitch); snap_to_scale (root 0-11, scale); limit (fold keys into keys by \
         octaves, clamp velocity). Direction: up, down, up_down, down_up.",
        Effect::Edit,
    ),
    (
        "add_playlist_track",
        "add_playlist_track",
        "Add a playlist track at the bottom, or at row index (0 is the top).",
        Effect::Edit,
    ),
    (
        "set_playlist_track",
        "set_playlist_track",
        "Rename, recolor, mute or set the track mode (normal, audio, instrument) of a playlist track.",
        Effect::Edit,
    ),
    (
        "place_pattern_clips",
        "place_pattern_clips",
        "Place pattern clips in the playlist, many per call. start is in ticks from the song start; \
         length defaults to the pattern length. Track ids come from project_snapshot. Returns the \
         clip ids.",
        Effect::Edit,
    ),
    (
        "place_audio_clip",
        "place_audio_clip",
        "Place a library audio file in the playlist as an audio clip on a new audio channel. start \
         is in ticks from the song start; length defaults to the whole file at the current tempo. \
         Returns the clip, channel and sample ids.",
        Effect::Edit,
    ),
    (
        "move_clips",
        "move_clips",
        "Move clips to a new start (ticks from the song start) and optionally another track. Clip \
         ids come from project_snapshot.",
        Effect::Edit,
    ),
    (
        "resize_clips",
        "resize_clips",
        "Set the length of clips in ticks, keeping their start (the app: drag a clip's right edge). \
         A pattern clip longer than its pattern repeats it. To trim a clip's start, move it with \
         move_clips, shorten it here and raise its offset with set_clip_source.",
        Effect::Edit,
    ),
    (
        "delete_clips",
        "delete_clips",
        "Delete playlist clips.",
        Effect::Destructive,
    ),
    (
        "clone_playlist_track",
        "clone_playlist_track",
        "Insert a copy of a playlist track below it: same name, color, height and mode, with copies of its clips. Returns the new track id.",
        Effect::Edit,
    ),
    (
        "delete_playlist_track",
        "delete_playlist_track",
        "Delete a playlist track with its clips.",
        Effect::Destructive,
    ),
    (
        "solo_playlist_track",
        "solo_playlist_track",
        "Mute every other unlocked track; again unmutes them all.",
        Effect::Edit,
    ),
    (
        "auto_name_playlist_track",
        "auto_name_playlist_track",
        "Name and color a track after its first clip.",
        Effect::Edit,
    ),
    (
        "chop_clips",
        "chop_clips",
        "Chop clips on each bar, beat or step line; returns the pieces.",
        Effect::Edit,
    ),
    (
        "make_clips_unique",
        "make_clips_unique",
        "Give clips their own copy of the pattern, audio channel or automation envelope they play \
         (FL's Make unique). Clips sharing a source share one copy. Returns the clips with their \
         new sources.",
        Effect::Edit,
    ),
    (
        "set_clip_source",
        "set_clip_source",
        "Point a clip at another pattern, audio clip channel or automation envelope, or change \
         its offset to slide the content inside a fixed start and length (slip edit).",
        Effect::Edit,
    ),
    (
        "set_audio_clip_fades",
        "set_audio_clip_fades",
        "Set an audio clip's fade in and fade out in ticks (FL: drag the clip's top corners) and \
         their curves: linear, equal_power, exponential, logarithmic or s_curve. Omitted fields \
         keep their value. Overlapping audio clips on one track crossfade on their own with an \
         equal power curve. Returns the clip with its audio settings.",
        Effect::Edit,
    ),
    (
        "set_audio_clip_stretch",
        "set_audio_clip_stretch",
        "Time stretch, pitch shift and reverse an audio clip. stretch is {mode: off}, \
         {mode: ratio, ratio: 0.25-4} (2 doubles the length) or {mode: tempo, source_bpm} to fit \
         a loop recorded at source_bpm to the song tempo. semitones (-12 to 12) and cents (-100 \
         to 100) shift the pitch without changing the length, unless varispeed is true (tape \
         style: +12 plays twice as fast). stretch_mode resample makes a longer clip also lower. \
         reverse plays the sample backwards. source_bpm declares the clip's own tempo; \
         follow_tempo switches following the song tempo from it. The clip length follows the \
         stretch unless resize is false. Omitted fields keep their value.",
        Effect::Edit,
    ),
    (
        "set_audio_clip_gain",
        "set_audio_clip_gain",
        "Set an audio clip's own gain in dB, -60 to 24. Returns the clip.",
        Effect::Edit,
    ),
    (
        "set_clips_muted",
        "set_clips_muted",
        "Mute or unmute playlist clips of any kind.",
        Effect::Edit,
    ),
    (
        "add_time_marker",
        "add_time_marker",
        "Add a named time marker to the playlist ruler. Returns the marker id.",
        Effect::Edit,
    ),
    (
        "set_time_marker",
        "set_time_marker",
        "Rename, move or set the action or time signature of a playlist time marker.",
        Effect::Edit,
    ),
    (
        "delete_time_marker",
        "delete_time_marker",
        "Delete a playlist time marker.",
        Effect::Destructive,
    ),
    (
        "set_loop_region",
        "set_loop_region",
        "Set the playlist time selection (ruler Ctrl+drag) in ticks; song play loops it.",
        Effect::Edit,
    ),
    (
        "clear_loop_region",
        "clear_loop_region",
        "Clear the playlist timeline selection.",
        Effect::Edit,
    ),
    (
        "set_launch_slot",
        "set_launch_slot",
        "Replace one slot of the launch grid (playlist track by scene) with a looping pattern, an \
         audio file or a stop; omit content to clear it.",
        Effect::Edit,
    ),
    (
        "set_performance_mode",
        "set_performance_mode",
        "Turn performance mode on or off and set when launches take effect. While on, clips \
         started with launch play instead of the pattern or song.",
        Effect::Edit,
    ),
];

const MIX: &[VariantSpec] = &[
    (
        "set_mixer_track",
        "set_mixer_track",
        "Change one mixer track setting: name, color, volume (0 to 2), pan (-1 to 1), muted, solo, \
         route_to (another mixer track index; routing must not loop), phase_inverted, swap_stereo, \
         stereo_separation (-1 mono to 1 wide), effects_bypassed (FX master switch), armed (record \
         arm), input (stereo input pair 0 to 15, 0 is inputs 1 and 2, or null), monitor (off, on, \
         auto: only while armed), record_wet (true prints effects into takes; needs monitoring) \
         or icon. Track 0 is master, \
         inserts are 1 to 32; armed, input, monitor and record_wet are inserts only.",
        Effect::Edit,
    ),
    (
        "set_mixer_send",
        "set_mixer_send",
        "Set a post-fader send from an insert (not master) to another mixer track; level is linear \
         gain 0 to 2, and 0 removes the send. sidechain true makes it FL's \"Sidechain to this \
         track\": it feeds the destination's sidechain input (compressor or gate with Sidechain set \
         to External, ducker with Trigger set to Sidechain) and carries no audio there; omit it \
         to keep the send's current kind.",
        Effect::Edit,
    ),
    (
        "create_peak_controller",
        "create_peak_controller",
        "Create a peak controller (FL's Fruity Peak Controller) that follows a mixer track's level \
         (after its effects, before its fader) and drives linked targets: any automation target, \
         such as a processor parameter or mixer volume. Optional targets link right away. Returns \
         the controller id.",
        Effect::Edit,
    ),
    (
        "set_peak_controller",
        "set_peak_controller",
        "Change one peak controller setting: name, source (mixer track), base (0 to 1, knob \
         position in silence), volume (-1 to 1 depth; negative ducks), tension (-1 to 1 curve), \
         attack_ms or release_ms (0 to 5000). base and volume are knob positions, not plain \
         units: on a processor parameter 0 is its min and 1 its max from get_processor_params \
         (log ranges along the knob), so a -24 to 12 dB output sits at 0 dB with base 0.667.",
        Effect::Edit,
    ),
    (
        "link_peak_controller",
        "link_peak_controller",
        "Link a peak controller to one more target it drives (up to 16). Linking a target twice \
         does nothing.",
        Effect::Edit,
    ),
    (
        "unlink_peak_controller",
        "unlink_peak_controller",
        "Stop a peak controller from driving a target.",
        Effect::Edit,
    ),
    (
        "delete_peak_controller",
        "delete_peak_controller",
        "Delete a peak controller and its links.",
        Effect::Destructive,
    ),
    (
        "create_internal_controller",
        "create_internal_controller",
        "Create an internal controller of any kind: peak (follows a mixer track's level), envelope \
         (a drawn envelope restarted by each note of a channel), keyboard (a channel's last note: \
         pitch is output 0, velocity output 1), formula (an expression over knobs a, b, c (0 to 1), \
         time (seconds) and beat (playhead beats), with numbers, + - * / % ^ (power, right \
         associative, tighter than unary minus), brackets, pi and functions sin cos tan abs sqrt \
         exp log floor ceil frac min max pow clamp(x, lo, hi); at most 256 bytes; the result is \
         clamped to 0..1. Auto-pan: link \"0.5 + 0.5 * sin(beat * pi)\" to a pan knob. Tremolo: \
         \"1 - a * (0.5 + 0.5 * sin(beat * 8 * pi))\" on a volume knob, a is depth) or xy (a \
         pad: X is output 0, Y output 1). Optional targets link right away, as for \
         link_internal_controller. Returns the id.",
        Effect::Edit,
    ),
    (
        "set_internal_controller",
        "set_internal_controller",
        "Change one internal controller setting: name (any kind); lfo {shape sine|triangle|saw|\
         square, speed_hz 0.01 to 40, sync_beats 1/16 to 64 to lock to the tempo, amount -1 to 1, \
         0 is off} (peak and envelope); channel (envelope, keyboard); points (envelope, ticks from \
         the note start, up to 64) and sustain (index of the point held while the note is held, \
         or null); key_low and key_high (keyboard pitch range); expression and a, b, c (formula); \
         x and y (xy), all knobs 0 to 1. Peak level settings use set_peak_controller.",
        Effect::Edit,
    ),
    (
        "link_internal_controller",
        "link_internal_controller",
        "Link an internal controller output (0, or 1 for xy Y and keyboard velocity) to a target, \
         sweeping the knob from min (default 0) to max (default 1) along curve (-1 to 1, default \
         0 linear); max below min inverts. Linking a linked target again changes its output and \
         range. Up to 16 targets per controller.",
        Effect::Edit,
    ),
    (
        "unlink_internal_controller",
        "unlink_internal_controller",
        "Stop an internal controller of any kind from driving a target.",
        Effect::Edit,
    ),
    (
        "delete_internal_controller",
        "delete_internal_controller",
        "Delete an internal controller of any kind and its links.",
        Effect::Destructive,
    ),
    (
        "add_effect",
        "add_effect",
        "Add an effect (id from list_processors) to a mixer track's chain. Returns the slot id.",
        Effect::Edit,
    ),
    (
        "remove_effect",
        "remove_effect",
        "Remove an effect slot.",
        Effect::Destructive,
    ),
    (
        "set_effect",
        "set_effect",
        "Enable or bypass an effect slot (enabled true or false), set its wet mix (0 dry to 1 wet), \
         or rename it (empty name restores the processor's name). Slot ids come from add_effect or \
         get_mixer_track.",
        Effect::Edit,
    ),
    (
        "move_effect",
        "move_effect",
        "Move an effect slot to another position in its track's chain.",
        Effect::Edit,
    ),
    (
        "replace_effect",
        "replace_effect",
        "Swap an effect slot's processor (id from list_processors), keeping its position, mix and \
         enabled state. The new processor starts from its defaults.",
        Effect::Destructive,
    ),
    (
        "unmute_all_mixer_tracks",
        "unmute_all_mixer_tracks",
        "Unmute every mixer track and end every solo.",
        Effect::Edit,
    ),
    (
        "set_effect_impulse",
        "set_effect_impulse",
        "Load an impulse response audio file (absolute library path, from search_samples or \
         browse_library) into an openstudio.convolver slot, which also selects its Loaded file \
         impulse, and/or set the stretch of every impulse (0.5 to 2). Other parameters keep their \
         values.",
        Effect::Edit,
    ),
    (
        "set_stutter_pattern",
        "set_stutter_pattern",
        "Draw pattern 1-16 of an openstudio.stutter (Reelcut) slot: volume (gain) and/or time \
         (read position: diagonal plays straight, flatter slows, falling reverses, a step down \
         repeats), each 2-64 [x, y] points 0 to 1, x never falling. Pattern param picks it. On \
         openstudio.slackline: slot 1-36 of each bank (Time slot, Volume slot params), points may \
         add a tension (-1 to 1) for the segment ending there, and time y is how live playback is: \
         1 is live, 0 a cycle late, flat plays normally, falling 1 per cycle stops, faster \
         reverses.",
        Effect::Edit,
    ),
    (
        "create_automation",
        "create_automation",
        "Create an automation envelope (values are knob positions 0 to 1) for a channel, mixer \
         track, mixer send level (send_level, the send must exist; 0 to 2 gain), effect slot mix \
         (effect_mix) or on/off (effect_enabled, on from 0.5), processor parameter or the tempo, \
         and optionally place its clip.",
        Effect::Edit,
    ),
    (
        "set_automation_points",
        "set_automation_points",
        "Replace the points of an automation envelope (ticks from its start, values 0 to 1, at least \
         two, the last after tick 0) and/or draw an LFO over a stretch of it.",
        Effect::Edit,
    ),
    (
        "delete_automation",
        "delete_automation",
        "Delete an automation envelope with its clips.",
        Effect::Destructive,
    ),
];

/// Channel rack tools: swing and channel operations.
const RACK: &[VariantSpec] = &[
    (
        "set_swing",
        "set_swing",
        "Set the global channel rack swing from 0 (straight) to 1 (off-beat steps half a step late).",
        Effect::Edit,
    ),
    (
        "set_mpe",
        "set_mpe",
        "Set how MIDI input reads MPE controllers: mode, members, bend_range.",
        Effect::Edit,
    ),
    (
        "clone_channel",
        "clone_channel",
        "Clone a channel with its notes in every pattern, right below it. Returns the new channel id.",
        Effect::Edit,
    ),
    (
        "move_channel",
        "move_channel",
        "Move a channel to another rack position (0 is the top).",
        Effect::Edit,
    ),
    (
        "fill_steps",
        "fill_steps",
        "Replace a channel's steps in a pattern with one every N steps from step `offset` (FL's \
         Fill each 2/4/8 steps). Piano roll notes stay. key picks the note the steps play, for \
         instrument and drum kit channels (Drum Synth: 36 kick, 38 snare, 42 hat); only steps on \
         that key are replaced.",
        Effect::Edit,
    ),
    (
        "transform_steps",
        "transform_steps",
        "Shift, reverse or randomize (seeded) a channel's steps in a pattern, within its loop_steps \
         or the pattern. Piano roll notes stay.",
        Effect::Edit,
    ),
    (
        "rename_channel_group",
        "rename_channel_group",
        "Rename a rack filter group on all its channels (an existing name merges); name null \
         deletes the group and keeps the channels.",
        Effect::Edit,
    ),
    (
        "assign_free_mixer_track",
        "assign_free_mixer_track",
        "Route a channel to the lowest mixer insert no channel feeds yet. Returns the insert.",
        Effect::Edit,
    ),
];

/// Sample kit tools: Loop Slicer loops and dumps, Drum Pads and Grain Cloud
/// samples.
const KITS: &[VariantSpec] = &[
    (
        "load_slicer_loop",
        "load_slicer_loop",
        "Load an audio file into a Loop Slicer channel (add_instrument_channel with processor \
         openstudio.slicer) and cut it into slices: one per transient (slicing {mode: onsets}, the \
         default), equal parts ({mode: grid, slices: 1 to 64}), every n beats ({mode: beats, beats}) \
         at your own markers ({mode: markers, starts_secs}), or as chop_audio does (syllables, ranges). Omit sample to cut the loaded loop \
         again; its markers are slices_secs in project_snapshot. Slice n plays on the base key \
         (parameter 0, default 60) + n. Returns each slice start in seconds.",
        Effect::Edit,
    ),
    (
        "load_drum_pad",
        "load_drum_pad",
        "Set the sample of one Drum Pads pad (processor openstudio.pads), pad 0 to 15. Omit layer to \
         replace every velocity layer; give layer 0 to 3 to replace that layer or add the next one. \
         Pad keys, tune, gain, pan, ADSR and choke group are parameters (get_processor_params).",
        Effect::Edit,
    ),
    (
        "load_grain_sample",
        "load_grain_sample",
        "Set the sample a Grain Cloud channel (add_instrument_channel with processor \
         openstudio.grain) sprays grains from. Its parameters stay: Root Key (MIDI) is the key that \
         plays the sample at its own pitch; grain size, density, position, spread, spray, pitch, \
         reverse and window are parameters (get_processor_params). On a Filament channel \
         (openstudio.filament) it is the audio, or .png picture, to resynthesize: Source becomes \
         File; Scan Speed, Freeze, Formant Keep and Noise Balance shape it.",
        Effect::Edit,
    ),
    (
        "load_preset",
        "load_preset",
        "Give an instrument channel or effect slot a ready-made sound: replace its processor state \
         with a preset for the same processor. preset is a factory id string from list_presets \
         (or {kind: factory, id}), or {kind: file, path} for an absolute .ospreset path. A preset for another \
         processor fails with invalid_argument and lists the compatible factory ids. Channels \
         start on default parameters, so load a preset after add_instrument_channel. One undo \
         step; reads back the owner's parameters.",
        Effect::Edit,
    ),
    (
        "randomize_processor",
        "randomize_processor",
        "Randomize a built-in instrument's or effect's parameters inside their ranges: amount \
         subtle nudges knobs, wild picks any value. Gain, output and level parameters stay put. \
         One undo step; reads back the owner's parameters.",
        Effect::Edit,
    ),
    (
        "set_plugin_sandbox",
        "set_plugin_sandbox",
        "Run a clap:, vst3: or au: plugin in its own process, so its crash only silences it (macOS and Linux).",
        Effect::Edit,
    ),
    (
        "chop_pattern",
        "chop_pattern",
        "Replace a sliced channel's notes with chops: slices in order, in a given sequence or \
         from a seed, every grid ticks or on the hits of rhythm, with rolls and pitches in \
         semitones cycling over the hits. No pattern makes a new one.",
        Effect::Edit,
    ),
    (
        "dump_slices",
        "dump_slices",
        "Replace a Loop Slicer channel's notes in a pattern with one note per slice, at the slice \
         starts converted to ticks at the current tempo, so the pattern replays the loop. shuffle \
         (a seed) plays the slices in a random order.",
        Effect::Edit,
    ),
    (
        "select_take",
        "select_take",
        "Choose the active take of a loop recording (group ids and take counts are in \
         project_snapshot's takes). Note takes swap the recorded channels' notes in the pattern and \
         keep edits made to the take that was active; audio takes unmute the chosen pass's clip and \
         mute the others. One undo step.",
        Effect::Edit,
    ),
];

/// Arguments of `list_processors`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListProcessorsArgs {
    /// Only instruments or only effects; omit for both.
    #[serde(default)]
    pub kind: Option<ProcessorKindSpec>,
}

/// A parameter value: plain units, or a label from `choices`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ParamInput {
    /// Value in the parameter's plain units.
    Number(f64),
    /// One of the parameter's `choices`, ignoring case, such as "sine".
    Label(String),
}

/// Arguments of `set_processor_param`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetParamArgs {
    /// Instrument channel, sampler channel or effect slot.
    pub owner: ProcessorOwner,
    /// Parameter id from get_processor_params.
    pub param: u32,
    /// A number inside the min..max that get_processor_params lists, or one
    /// of its choices for a choice or on/off parameter; omitted returns it
    /// to the default.
    #[serde(default)]
    pub value: Option<ParamInput>,
}

/// Arguments of `set_processor_params`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetParamsArgs {
    /// Instrument channel, sampler channel or effect slot.
    pub owner: ProcessorOwner,
    /// Values by parameter name, such as {"Mix": 0.3, "Sync": "1/8D"}.
    pub params: BTreeMap<String, ParamInput>,
}

fn owner_params(studio: &mut Studio, owner: ProcessorOwner) -> Result<Vec<ParamView>, ToolError> {
    let read = CatalogQuery::OwnerParams { owner };
    match studio.request(RequestPayload::Catalog(read))? {
        Response::Params { params } => Ok(params),
        _ => Err(ToolError::Unexpected("no parameter list".into())),
    }
}

/// The value a label stands for: the index of the matching choice from
/// `min`.
fn label_value(view: &ParamView, label: &str) -> Result<f64, ToolError> {
    let wanted = label.trim();
    match view
        .choices
        .iter()
        .position(|choice| choice.eq_ignore_ascii_case(wanted))
    {
        Some(index) => Ok(view.min + index as f64),
        None if view.choices.is_empty() => Err(ToolError::Arguments(format!(
            "{} takes a number from {} to {}, not \"{label}\"",
            view.name, view.min, view.max
        ))),
        None => Err(ToolError::Arguments(format!(
            "{} has no choice \"{label}\"; choices: {}",
            view.name,
            view.choices.join(", ")
        ))),
    }
}

fn set_params(studio: &mut Studio, args: SetParamsArgs) -> ToolResult {
    if args.params.is_empty() {
        return Err(ToolError::Arguments("params names no parameter".into()));
    }
    let views = owner_params(studio, args.owner)?;
    let mut commands = Vec::with_capacity(args.params.len());
    let mut changed = Vec::with_capacity(args.params.len());
    for (name, input) in &args.params {
        let wanted = name.trim();
        let view = views
            .iter()
            .find(|view| view.name.eq_ignore_ascii_case(wanted))
            .ok_or_else(|| unknown_param(&views, wanted))?;
        let value = match input {
            ParamInput::Number(value) => *value,
            ParamInput::Label(label) => label_value(view, label)?,
        };
        changed.push(view.id);
        commands.push(Command::SetProcessorParam {
            owner: args.owner,
            param: view.id,
            value: Some(value),
        });
    }
    studio.request(RequestPayload::Batch {
        label: Some(SET_PARAMS_UNDO_LABEL.into()),
        commands,
    })?;
    let now: Vec<_> = owner_params(studio, args.owner)?
        .into_iter()
        .filter(|view| changed.contains(&view.id))
        .map(|view| json!({"name": view.name, "display": view.display, "value": view.value}))
        .collect();
    Ok(json!({"owner": args.owner, "params": now}))
}

/// Names the parameters that share a word with `wanted`, else the first few.
fn unknown_param(views: &[ParamView], wanted: &str) -> ToolError {
    let lower = wanted.to_ascii_lowercase();
    let near = |view: &&ParamView| {
        let name = view.name.to_ascii_lowercase();
        lower.split_whitespace().any(|word| name.contains(word))
    };
    let names = |found: Vec<&ParamView>| {
        found
            .into_iter()
            .take(PARAM_NAMES_LISTED)
            .map(|view| view.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut close = names(views.iter().filter(near).collect());
    if close.is_empty() {
        close = names(views.iter().collect());
    }
    ToolError::Arguments(format!(
        "no parameter \"{wanted}\"; there is {close}. get_processor_params lists them all"
    ))
}

fn set_param(registry: &mut ToolRegistry) {
    registry.add::<SetParamArgs, _>(
        "set_processor_param",
        "Set an instrument or effect parameter in its plain units, or by label for a choice or \
         on/off parameter (\"sine\", \"on\"); ids, ranges and choices come from \
         get_processor_params. On a sampler channel (add_sampler_channel) the first change turns \
         it into an openstudio.sampler instrument channel playing the same file.",
        Effect::Edit,
        |studio, args| {
            let value = match args.value {
                None => None,
                Some(ParamInput::Number(value)) => Some(value),
                Some(ParamInput::Label(label)) => {
                    let views = owner_params(studio, args.owner)?;
                    let view =
                        views
                            .iter()
                            .find(|view| view.id == args.param)
                            .ok_or_else(|| {
                                ToolError::Arguments(format!("parameter {} not found", args.param))
                            })?;
                    Some(label_value(view, &label)?)
                }
            };
            let command = Command::SetProcessorParam {
                owner: args.owner,
                param: args.param,
                value,
            };
            run(studio, RequestPayload::Command(command))
        },
    );
    registry.add::<SetParamsArgs, _>(
        "set_processor_params",
        "Set several parameters of one instrument or effect by name in one undo step, such as \
         {\"Low cut on\": \"On\", \"Low cut freq\": 180}. Values are numbers in plain units or \
         choice labels, as in set_processor_param; the params of a list_presets fx_chain entry \
         can be passed unchanged. If one name or value is wrong nothing changes. Returns the \
         new values.",
        Effect::Edit,
        set_params,
    );
}

/// Arguments of `get_processor_params`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessorParamsArgs {
    /// A processor id, for its parameters at their defaults.
    #[serde(default)]
    pub processor: Option<String>,
    /// An instrument channel or effect slot, for its current values.
    #[serde(default)]
    pub owner: Option<ProcessorOwner>,
}

fn catalog(registry: &mut ToolRegistry) {
    registry.add::<ListProcessorsArgs, _>(
        "list_processors",
        "Instruments and effects that can be added, with their ids: built-ins (openstudio.*) and \
         hosted plugins (au:, vst3:, clap:). Headless mode lists every Audio Unit plus the VST3 and \
         CLAP plugins the app found in its last scan.",
        Effect::Read,
        |studio, args| {
            let payload = RequestPayload::Catalog(CatalogQuery::Processors { kind: args.kind });
            Ok(serde_json::to_value(studio.request(payload)?)?)
        },
    );
    registry.add::<ProcessorParamsArgs, _>(
        "get_processor_params",
        "Parameter ids, ranges and values of a processor kind (give processor) or of an existing \
         instrument channel, sampler channel or effect slot (give owner). Choice and on/off \
         parameters list their labels in choices, value order from min. unit is db, hz, ms, \
         semitones or percent (a 0 to 1 fraction: 0.6 is 60%). A sampler channel lists the \
         openstudio.sampler parameters it takes.",
        Effect::Read,
        |studio, args| {
            let read = match (args.processor, args.owner) {
                (Some(processor), None) => CatalogQuery::ProcessorParams { processor },
                (None, Some(owner)) => CatalogQuery::OwnerParams { owner },
                _ => {
                    return Err(ToolError::Arguments(
                        "give exactly one of processor or owner".into(),
                    ));
                }
            };
            Ok(serde_json::to_value(
                studio.request(RequestPayload::Catalog(read))?,
            )?)
        },
    );
}

/// Registers the command tools.
pub fn register(registry: &mut ToolRegistry) {
    add_variants::<Command>(registry, "op", BUILD, "", RequestPayload::Command);
    add_variants::<Command>(registry, "op", MIX, "", RequestPayload::Command);
    add_variants::<Command>(registry, "op", RACK, "", RequestPayload::Command);
    add_variants::<Command>(registry, "op", KITS, "", RequestPayload::Command);
    set_param(registry);
    catalog(registry);
}
