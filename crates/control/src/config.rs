//! Crate-wide constants.

/// Highest MIDI key.
pub const MIDI_KEY_MAX: u8 = 127;
/// Velocity of a note or step when the command gives none.
pub const DEFAULT_VELOCITY: f32 = 0.8;
/// Name of a layer channel added without one.
pub const LAYER_NAME: &str = "Layer";
/// Most steps one `set_steps` command may address.
pub const MAX_STEPS: usize = 4_096;
/// Most commands one batch may carry. The app applies a batch on its main
/// thread in one go, and a full 16 MiB line of small commands held it for
/// over 30 seconds.
pub const MAX_BATCH_COMMANDS: usize = 10_000;
/// Bars of 4/4 a song may span. Notes, clips, automation, pattern lengths,
/// the loop region and render ranges all end inside them, so a typo'd tick
/// cannot make a render run for years or a tempo map fill memory.
pub const MAX_SONG_BARS: u64 = 9_999;
/// Last tick a song position may reach: `MAX_SONG_BARS` bars of 4/4.
pub const MAX_SONG_TICKS: u64 = MAX_SONG_BARS * 4 * studio_core::PPQ as u64;
/// Highest sample rate a render takes. Above it a long song would need
/// gigabytes of buffer.
pub const RENDER_SAMPLE_RATE_MAX: u32 = 384_000;
/// Most notes one `write_notes` command may add.
pub const MAX_NOTES_PER_COMMAND: usize = 100_000;
/// Fewest points an automation envelope needs.
pub const MIN_AUTOMATION_POINTS: usize = 2;
/// `set_time_marker` signature value that clears a marker's time signature.
pub const NO_MARKER_SIGNATURE: &str = "none";
/// Between the numerator and denominator of a written time signature.
pub const SIGNATURE_SEPARATOR: char = '/';
/// Name of a new automation envelope when the command gives none.
pub const DEFAULT_AUTOMATION_NAME: &str = "Automation";
/// Instrument of channels a MIDI import adds when the command names none.
pub const DEFAULT_MIDI_INSTRUMENT: &str = studio_plugin::builtin::SYNTH_ID;
/// Label of an undo step made from several commands.
pub const BATCH_LABEL: &str = "Control batch";
/// Most library search results one query returns.
pub const LIBRARY_SEARCH_LIMIT: usize = 200;
/// Sample rate used to read processor parameter lists.
pub const CATALOG_SAMPLE_RATE: u32 = studio_core::DEFAULT_SAMPLE_RATE;
/// Block size used to read processor parameter lists.
pub const CATALOG_BLOCK_FRAMES: usize = studio_engine::config::MAX_BLOCK_FRAMES;
/// Choice labels of an on/off parameter, for values 0 and 1.
pub const TOGGLE_CHOICES: [&str; 2] = ["Off", "On"];
/// Grid of `transform_notes` quantize when the command gives none (a step).
pub const DEFAULT_NOTE_TOOL_GRID: u64 = 24;
/// Quantize strength when the command gives none, in percent.
pub const DEFAULT_QUANTIZE_STRENGTH: u8 = 100;
/// Arpeggio note length when the command gives none, in percent of the step.
pub const DEFAULT_ARP_GATE_PERCENT: u8 = 80;
/// Arpeggio octaves when the command gives none.
pub const DEFAULT_TOOL_OCTAVES: u8 = 1;
/// Most piece lengths one chop may cycle through.
pub const MAX_CHOP_LENGTHS: usize = 64;
/// Shortest chop piece, in ticks.
pub const MIN_CHOP_PIECE: u64 = 2;
/// List argument names used in per-entry errors.
pub const NOTES_FIELD: &str = "notes";
/// See `NOTES_FIELD`.
pub const POINTS_FIELD: &str = "points";
/// See `NOTES_FIELD`.
pub const CLIPS_FIELD: &str = "clips";
/// See `NOTES_FIELD`.
pub const RESIZES_FIELD: &str = "resizes";
/// See `NOTES_FIELD`.
pub const MOVES_FIELD: &str = "moves";
/// Most valid ids a not-found error lists, the ones closest to the bad id.
pub const NEARBY_IDS_SHOWN: usize = 12;
/// Tool that lists every id, named in not-found errors.
pub const SNAPSHOT_TOOL: &str = "project_snapshot";
/// Processor kind names used in error messages, as `ProcessorKindSpec`
/// serializes them.
pub const KIND_INSTRUMENT: &str = "instrument";
/// See `KIND_INSTRUMENT`.
pub const KIND_EFFECT: &str = "effect";
/// Lowest Ogg Vorbis quality, as oggenc's `-q`.
pub const OGG_QUALITY_MIN: i8 = -1;
/// Highest Ogg Vorbis quality.
pub const OGG_QUALITY_MAX: i8 = 10;
/// Ogg Vorbis quality when the request gives none.
pub const DEFAULT_OGG_QUALITY: i8 = 6;
/// MP3 bitrate in kbps when the request gives none.
pub const DEFAULT_MP3_KBPS: u32 = 320;
/// True-peak ceiling of a loudness target when the request gives none.
pub const DEFAULT_TRUE_PEAK_CEILING_DBTP: f32 = -1.0;
/// Whether renders reduced to 16 or 24 bits are dithered when the request
/// does not say.
pub const DEFAULT_DITHER: bool = true;
/// Loudness targets a render accepts, in LUFS.
pub const LOUDNESS_TARGET_RANGE: std::ops::RangeInclusive<f32> = -70.0..=0.0;
/// True-peak ceilings a render accepts, in dBTP.
pub const TRUE_PEAK_CEILING_RANGE: std::ops::RangeInclusive<f32> = -20.0..=0.0;
/// Fixed level gains a render accepts, in dB.
pub const LEVEL_GAIN_RANGE: std::ops::RangeInclusive<f32> = -60.0..=24.0;
/// Normalize ceilings a render accepts, in dBFS.
pub const NORMALIZE_CEILING_RANGE: std::ops::RangeInclusive<f32> = -60.0..=0.0;
/// File extensions of the render formats, lower case.
pub const WAV_EXTENSION: &str = "wav";
/// See `WAV_EXTENSION`.
pub const FLAC_EXTENSION: &str = "flac";
/// See `WAV_EXTENSION`.
pub const MP3_EXTENSION: &str = "mp3";
/// See `WAV_EXTENSION`.
pub const OGG_EXTENSION: &str = "ogg";
/// Name of the master stem file, after the base name.
pub const MASTER_STEM_NAME: &str = "Master";
/// Most files of one export rendered at once. Each holds up to a whole song
/// of audio in memory.
pub const RENDER_FILES_AT_ONCE: usize = 8;
/// Separator between the base name and the track in stem file names.
pub const STEM_SEPARATOR: &str = " - ";
/// Folder next to the project file that consolidated audio goes into.
pub const CONSOLIDATE_DIR: &str = studio_core::RENDERED_DIR;
/// File name stem of consolidated audio; a number follows.
pub const CONSOLIDATE_FILE_STEM: &str = "Consolidated";
/// Label of the consolidate undo step.
pub const CONSOLIDATE_LABEL: &str = "Consolidate";
/// Master gain of a consolidate render: +3 dB, so the audio clip, which
/// plays through a centred voice's constant-power pan law, matches the clips
/// it replaces.
pub const CONSOLIDATE_MASTER_GAIN: f32 = std::f32::consts::SQRT_2;
/// Undo label of a pattern bounce.
pub const BOUNCE_PATTERN_LABEL: &str = "Render pattern to audio";
/// File name stem of resampled audio when none is given; a number follows.
pub const RESAMPLE_FILE_STEM: &str = "Resampled";
/// Label of the resample undo step.
pub const RESAMPLE_LABEL: &str = "Resample";
/// Undo label of a clip that plays its pitch-edited render.
pub const PITCH_RENDER_LABEL: &str = "Edit pitch";
/// Undo label of a pattern made from sung notes.
pub const PITCH_NOTES_LABEL: &str = "Pitch to notes";
/// Most numbered consolidate files tried before giving up on a free name.
pub const CONSOLIDATE_MAX_FILES: u32 = 10_000;
/// Shown in a preset mismatch error when the target's processor has no
/// factory presets.
pub const NO_COMPATIBLE_PRESETS: &str = "none";
