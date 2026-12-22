//! Session request types and the headless session.

use std::path::PathBuf;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    ChannelId, ClipId, EffectSlotId, MixerTrackIndex, PatternId, PlaylistTrackId, Project, Tick,
};
use studio_plugin::Registry;
use studio_project::History;

use crate::chop::{AnalyzeAudioSpec, AudioToMidiSpec, ChopAudioSpec};
use crate::command::{PresetChange, PresetSpec, ScaleSpec};
use crate::library::Library;
use crate::model::{
    AudioFormatSpec, BitDepthSpec, FadeCurveSpec, LaunchAction, LaunchQuantizeSpec, LevelSpec,
    PanelSpec, PatternEditorSpec, PlayModeSpec, ProcessorOwner, RangeSpec, SampleTargetSpec,
    TailSpec, TemplateSpec, ThemeSpec,
};

/// File, render and history requests. Handled by the headless session and
/// by the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionCommand {
    /// Replace the open project with a new one from the default template.
    New {
        /// Project name.
        #[serde(default)]
        name: Option<String>,
        /// Drop unsaved changes instead of refusing; defaults to false.
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// Open a project file.
    Open {
        /// Absolute path to a .osp file.
        path: PathBuf,
    },
    /// Save the project.
    Save {
        /// Absolute path; omitted saves to the file it came from.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    /// Render the song, or a stretch of it, to a WAV, FLAC, MP3 or Ogg file.
    Render(RenderSpec),
    /// Render the master mix and one file per mixer track into a folder.
    RenderStems(StemSpec),
    /// Render clips to one audio file and replace them with an audio clip
    /// on the earliest clip's track, as one undo step.
    Consolidate(ConsolidateSpec),
    /// Render a pattern to one audio file and place it as an audio clip,
    /// keeping the pattern and its clips, as one undo step.
    BouncePattern(BouncePatternSpec),
    /// Render a stretch of the song, a mixer track or a channel to a WAV,
    /// and place it or put it in place of its source, as one undo step.
    Resample(ResampleSpec),
    /// Measure an audio file, clip or channel sample.
    AnalyzeAudio(AnalyzeAudioSpec),
    /// Cut audio into a Loop Slicer channel, as one undo step.
    ChopAudio(ChopAudioSpec),
    /// Turn audio into the notes of a pattern, as one undo step.
    AudioToMidi(AudioToMidiSpec),
    /// Write notes to a Standard MIDI File (type 1, one track per channel,
    /// with the tempo and time signature), as FL's File > Export > MIDI file.
    ExportMidi {
        /// Absolute path of the .mid file to write.
        path: PathBuf,
        /// Pattern to export from its start; omitted exports the playlist
        /// arrangement.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
    },
    /// Write the project and every sample, impulse and patch file it uses
    /// into one .zip with relative paths, as FL's File > Export > Zipped
    /// loop package.
    ExportPackage {
        /// Absolute path of the .zip file to write.
        path: PathBuf,
    },
    /// Unpack a .zip package into a folder and open its project.
    OpenPackage {
        /// Absolute path to a .zip package.
        path: PathBuf,
        /// Absolute folder to unpack into, missing or empty; defaults to a
        /// folder named after the zip, beside it.
        #[serde(default)]
        dir: Option<PathBuf>,
    },
    /// Read an FL Studio .flp project into a new, untitled project, as
    /// opening a .flp in the app does. Save it as .osp to keep it.
    ImportFlp {
        /// Absolute path to a .flp file.
        path: PathBuf,
        /// Drop unsaved changes instead of refusing; defaults to false.
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// Replace the open project with a new, untitled one from a template,
    /// as FL's File > New from template.
    NewFromTemplate {
        /// Which template.
        template: TemplateSpec,
        /// Drop unsaved changes instead of refusing; defaults to false.
        #[serde(default)]
        discard_unsaved: bool,
    },
    /// Save the open project as a user template, replacing one with the
    /// same name. The project keeps its own file.
    SaveTemplate {
        /// Template name: a file name without extension.
        name: String,
    },
    /// List the built-in and user templates.
    ListTemplates,
    /// Save an instrument channel's or effect slot's current state as a user
    /// preset, replacing one with the same name for the same processor.
    SavePreset {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Preset name, 1 to 64 characters.
        name: String,
        /// Browser tags, such as "bass" or "dark".
        #[serde(default)]
        tags: Vec<String>,
    },
    /// Rename or delete a user preset, or star or unstar any preset.
    EditPreset {
        /// Factory preset id or user preset file.
        preset: PresetSpec,
        /// What to change.
        change: PresetChange,
    },
    /// Apply edits to an audio file and write the result to a new WAV
    /// file, optionally placing it in the playlist.
    EditAudioFile(AudioEditSpec),
    /// Find the notes sung in an audio clip or file, change them one by one,
    /// and report them, render them to a new WAV or write them to a pattern.
    EditPitch {
        /// Source, edits and what to do. Nested, since it has an `op` of its
        /// own.
        spec: PitchSpec,
    },
    /// Undo the last step.
    Undo,
    /// Redo the last undone step.
    Redo,
}

/// A render request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenderSpec {
    /// Absolute file path; its extension picks the format.
    pub path: PathBuf,
    /// 8000 to 384000; default 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Default: from the extension.
    #[serde(default)]
    pub format: Option<AudioFormatSpec>,
    /// WAV and FLAC sample format; default pcm16.
    #[serde(default)]
    pub bit_depth: Option<BitDepthSpec>,
    /// Default leave.
    #[serde(default)]
    pub tail: Option<TailSpec>,
    /// Default song.
    #[serde(default)]
    pub range: Option<RangeSpec>,
    /// Default 320.
    #[serde(default)]
    pub mp3_kbps: Option<u32>,
    /// -1 to 10; default 6.
    #[serde(default)]
    pub ogg_quality: Option<i8>,
    /// TPDF dither to pcm16/24; default true.
    #[serde(default)]
    pub dither: Option<bool>,
    /// Level after rendering; default off.
    #[serde(default)]
    pub level: Option<LevelSpec>,
    /// Render only this pattern (FL pattern mode).
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub pattern: Option<PatternId>,
}

/// A stem render request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StemSpec {
    /// Absolute path of an existing folder.
    pub dir: PathBuf,
    /// File name start; default the project name.
    #[serde(default)]
    pub name: Option<String>,
    /// 8000 to 384000; default 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Default wav.
    #[serde(default)]
    pub format: Option<AudioFormatSpec>,
    /// WAV and FLAC sample format; default pcm16.
    #[serde(default)]
    pub bit_depth: Option<BitDepthSpec>,
    /// Default leave.
    #[serde(default)]
    pub tail: Option<TailSpec>,
    /// Default song.
    #[serde(default)]
    pub range: Option<RangeSpec>,
    /// Default 320.
    #[serde(default)]
    pub mp3_kbps: Option<u32>,
    /// -1 to 10; default 6.
    #[serde(default)]
    pub ogg_quality: Option<i8>,
    /// TPDF dither to pcm16/24; default true.
    #[serde(default)]
    pub dither: Option<bool>,
    /// Level after rendering; default off.
    #[serde(default)]
    pub level: Option<LevelSpec>,
    /// Render only this pattern (FL pattern mode).
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub pattern: Option<PatternId>,
}

/// A consolidate request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConsolidateSpec {
    /// Pattern or audio clip ids, from project_snapshot.
    #[schemars(with = "Vec<u64>")]
    pub clips: Vec<ClipId>,
    /// Absolute folder for the audio file, created if missing; defaults to
    /// a "Rendered" folder next to the project file.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// 8000 to 384000; default 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Sound past the clips' end: leave (default, one second), cut or wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
}

/// A pattern bounce request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BouncePatternSpec {
    /// Pattern id, from project_snapshot.
    #[schemars(with = "u32")]
    pub pattern: PatternId,
    /// Playlist track for the audio clip.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Start of the audio clip in ticks; the pattern renders as if it
    /// started there, with any automation.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Absolute folder for the audio file, created if missing; defaults to
    /// a "Rendered" folder next to the project file.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// 8000 to 384000; default 48000.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Sound past the pattern's end: leave (default, one second), cut or
    /// wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
}

/// What a resample renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResampleSourceSpec {
    /// Everything, without the master track's effects.
    Song,
    /// A mixer track soloed, with its effects.
    MixerTrack {
        /// Insert index, 1 or up.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// One channel, through its mixer track.
    Channel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
}

/// What happens to the resampled file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResampleModeSpec {
    /// Only written.
    File,
    /// Also placed as an audio clip where it was rendered.
    #[default]
    Place,
    /// Placed, with the source silenced in that range.
    Replace,
}

/// A resample request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResampleSpec {
    /// What to render.
    pub source: ResampleSourceSpec,
    /// Default song.
    #[serde(default)]
    pub range: RangeSpec,
    /// Default place.
    #[serde(default)]
    pub mode: ResampleModeSpec,
    /// Playlist track of the clip; default a free one.
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub track: Option<PlaylistTrackId>,
    /// File name start; default "Resampled".
    #[serde(default)]
    pub name: Option<String>,
    /// Absolute folder; default "Rendered" next to the project file.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// 8000 to 384000; default 48000. The app uses its engine's rate.
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// Sound past the end: cut (default), leave or wrap.
    #[serde(default)]
    pub tail: Option<TailSpec>,
}

/// An offline audio file edit: decode `source`, apply `ops` in order, write
/// `output` as a 32-bit float WAV at the source's sample rate. `resolve`
/// fills in what `replace` implies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudioEditSpec {
    /// Absolute path of the audio file to read. Omitted, the file `replace`
    /// plays now.
    #[serde(default)]
    pub source: Option<PathBuf>,
    /// Absolute path of the .wav file to write. Omitted with `replace`, a
    /// new file in the `Samples` folder beside the project.
    #[serde(default)]
    pub output: Option<PathBuf>,
    /// Edits applied in order; cut and copy feed later pastes.
    pub ops: Vec<AudioEditOpSpec>,
    /// Allow `output` to be the source file. Off by default, so the source
    /// is never replaced by accident.
    #[serde(default)]
    pub overwrite: bool,
    /// Move every range end and position to the nearest zero crossing
    /// within 10 ms.
    #[serde(default)]
    pub snap: bool,
    /// Place the written file in the playlist as an audio clip, in the same
    /// request and one undo step.
    #[serde(default)]
    pub place: Option<AudioPlaceSpec>,
    /// Point this clip or channel at the written file, in the same request
    /// and one undo step.
    #[serde(default)]
    pub replace: Option<SampleTargetSpec>,
}

/// Where an edited file goes in the playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AudioPlaceSpec {
    /// Playlist track id, from project_snapshot or the add_playlist_track result.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Start in ticks from the song start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Mixer track index the clip's new audio channel feeds; defaults to 0 (master).
    #[serde(default)]
    #[schemars(with = "Option<u16>")]
    pub mixer_track: Option<MixerTrackIndex>,
}

/// A range of frames, `start` up to but not including `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FrameRangeSpec {
    /// First frame.
    pub start: usize,
    /// Frame after the last.
    pub end: usize,
}

/// One audio edit. Ranges are in frames at the file's own sample rate and
/// must lie inside the audio as it is at that point in the list; omitted
/// ranges cover the whole audio.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum AudioEditOpSpec {
    /// Copy the range to the clipboard, then delete it.
    Cut {
        /// Frames to cut.
        range: FrameRangeSpec,
    },
    /// Copy the range to the clipboard.
    Copy {
        /// Frames to copy.
        range: FrameRangeSpec,
    },
    /// Insert the clipboard at a frame.
    Paste {
        /// Frame the clipboard starts at.
        at: usize,
    },
    /// Remove the range.
    Delete {
        /// Frames to remove.
        range: FrameRangeSpec,
    },
    /// Keep only the range.
    Trim {
        /// Frames to keep.
        range: FrameRangeSpec,
    },
    /// Silence the range, keeping the length.
    Silence {
        /// Frames to silence.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
    },
    /// Scale to a peak or a loudness.
    Normalize {
        /// Frames to scale.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
        /// Peak to reach in dBFS; defaults to 0.
        #[serde(default)]
        peak_db: Option<f32>,
        /// Integrated loudness to reach instead, such as -14.
        #[serde(default)]
        lufs: Option<f32>,
    },
    /// Remove each channel's constant offset.
    RemoveDc {
        /// Frames to center.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
    },
    /// Crossfade a loop's end so it repeats without a click.
    CrossfadeLoop {
        /// The loop. One from frame 0 gets `fade` shorter.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
        /// Crossfade frames, at most half the loop.
        fade: usize,
    },
    /// Learn the noise for `reduce_noise`.
    LearnNoise {
        /// 2048 or more frames of only noise.
        range: FrameRangeSpec,
    },
    /// Lower the learned noise.
    ReduceNoise {
        /// Frames to clean.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
        /// 0 to 1; defaults to 0.7.
        #[serde(default)]
        amount: Option<f32>,
    },
    /// Play the range backwards.
    Reverse {
        /// Frames to reverse.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
    },
    /// Fade up from silence over the range.
    FadeIn {
        /// Frames of the fade.
        range: FrameRangeSpec,
        /// Shape.
        #[serde(default)]
        curve: FadeCurveSpec,
    },
    /// Fade down to silence over the range.
    FadeOut {
        /// Frames of the fade.
        range: FrameRangeSpec,
        /// Shape.
        #[serde(default)]
        curve: FadeCurveSpec,
    },
    /// Change the level by `db` decibels.
    Gain {
        /// Frames to change.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
        /// Change in decibels; negative is quieter.
        db: f32,
    },
    /// Insert silence at a frame.
    InsertSilence {
        /// Frame the silence starts at.
        at: usize,
        /// Frames of silence.
        frames: usize,
    },
    /// Keep one part of the sound. Median filtering, no model: harmonic is
    /// held tones, percussive is hits and consonants. Mid and side need
    /// stereo.
    Isolate {
        /// Frames to change; omitted changes everything.
        #[serde(default)]
        range: Option<FrameRangeSpec>,
        /// Part to keep.
        part: IsolatePartSpec,
    },
}

/// A part of a sound to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum IsolatePartSpec {
    /// Held tones.
    Harmonic,
    /// Hits, consonants and noise.
    Percussive,
    /// What left and right share.
    Mid,
    /// How left and right differ.
    Side,
}

/// A pitch edit. A `clip` starts from its saved note edits, a `source`
/// clean.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PitchSpec {
    /// What to do with the notes.
    pub op: PitchOpSpec,
    /// Audio clip to edit. Give this or `source`.
    #[serde(default)]
    #[schemars(with = "Option<u64>")]
    pub clip: Option<ClipId>,
    /// Absolute path of an audio file.
    #[serde(default)]
    pub source: Option<PathBuf>,
    /// Root of the scale; 0 is C.
    #[serde(default)]
    pub root: Option<u8>,
    /// Scale correction pulls to; default chromatic.
    #[serde(default)]
    pub scale: Option<ScaleSpec>,
    /// Pull of all notes to the scale, 0 (default) to 1.
    #[serde(default)]
    pub correction: Option<f32>,
    /// Glide between touching notes, 0 to 500; default 40.
    #[serde(default)]
    pub transition_ms: Option<f32>,
    /// Applied in order; splits and joins renumber later notes.
    #[serde(default)]
    pub edits: Vec<PitchEditSpec>,
    /// render: absolute folder for the file; defaults to a "Rendered"
    /// folder next to the project file.
    #[serde(default)]
    pub dir: Option<PathBuf>,
    /// to_midi: channel for the notes; default a new synth channel.
    #[serde(default)]
    #[schemars(with = "Option<u32>")]
    pub channel: Option<ChannelId>,
    /// to_midi: pattern name; default the file name.
    #[serde(default)]
    pub name: Option<String>,
}

/// What a pitch request does with the edited notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PitchOpSpec {
    /// Only list the notes.
    Detect,
    /// Write a new WAV; a `clip` then plays it.
    Render,
    /// Write the notes to a new pattern.
    ToMidi,
}

/// Changes to one sung note. Times are seconds in the result.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PitchEditSpec {
    /// Index from 0; omitted changes every note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<usize>,
    /// Drop earlier edits of the note first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reset: bool,
    /// Join with the next note.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join: bool,
    /// New start; stretches the audio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    /// New end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    /// Semitones from the sung pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semitones: Option<f32>,
    /// MIDI key to move to, instead of `semitones`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<f32>,
    /// Overrides the global correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction: Option<f32>,
    /// Slow pitch movement kept: 0 none, 1 as sung, 2 double.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drift: Option<f32>,
    /// Vibrato kept, 0 to 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vibrato: Option<f32>,
    /// Formant shift, -12 to 12 semitones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formant: Option<f32>,
    /// -60 to 24.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<f32>,
    /// Split here, after the changes above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_at: Option<f64>,
}

/// Transport and selection requests. They change what the running app plays
/// or shows, not the saved song, so only the app handles them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCommand {
    /// Start playback.
    Play,
    /// Stop playback and return to the start.
    Stop,
    /// Choose pattern or song playback.
    SetPlayMode {
        /// Play mode.
        mode: PlayModeSpec,
    },
    /// Move the playhead.
    SetPosition {
        /// Position in ticks (96 per quarter note) from the song or pattern start.
        #[schemars(with = "u64")]
        position: Tick,
    },
    /// Make a pattern the selected one in the channel rack and piano roll.
    SelectPattern {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// Open a panel, bring it to the front and focus it. An open panel stays
    /// open.
    ShowPanel {
        /// Which panel.
        panel: PanelSpec,
    },
    /// Make a channel the only selected one, the piano roll's target.
    SelectChannel {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Show a channel's notes in the piano roll, as the channel rack's
    /// "Piano roll" menu item does.
    OpenPianoRoll {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Pattern to make current first; omitted keeps the current one.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
        /// Pattern tick.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        at: Option<Tick>,
        /// Key.
        #[serde(default)]
        key: Option<u8>,
    },
    /// Open a pattern the way double-clicking its playlist clip does: the
    /// piano roll when it holds piano roll notes, else the channel rack.
    EditPattern {
        /// Pattern id, from project_snapshot or create_pattern.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Open the other editor, like Alt+double-click.
        #[serde(default)]
        alternate: bool,
        /// Pattern tick.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        at: Option<Tick>,
    },
    /// Report the current pattern, selected channels, open panels and
    /// transport. Changes nothing.
    DescribeUi,
    /// Read what a Visualizer or Spectrum Analyzer effect shows now: peak
    /// and RMS levels and the spectrum.
    ReadVisualizer {
        /// Effect slot id of a Visualizer or Spectrum Analyzer.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
        /// Log-spaced spectrum bands from 20 Hz to 20 kHz; defaults to 16,
        /// at most 128.
        #[serde(default)]
        bands: Option<usize>,
    },
    /// Read the live meters of a built-in effect: input and output peaks,
    /// gain reduction and the output's stereo picture.
    ReadEffectMeters {
        /// Effect slot id of a built-in effect.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// Open an audio file in the audio editor panel and show the panel.
    OpenAudioEditor {
        /// Absolute path to an audio file inside a library folder.
        path: PathBuf,
    },
    /// Open an audio clip or an audio file in the pitch editor panel and
    /// show the panel. Give one of the two.
    OpenPitchEditor {
        /// Audio clip id.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        clip: Option<ClipId>,
        /// Absolute path to an audio file inside a library folder.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    /// Write the notes played on MIDI inputs in the last minutes into the
    /// current pattern, for the selected channel, as FL's "Dump score log
    /// to selected pattern". The first note lands on the pattern start.
    DumpScoreLog {
        /// How far back to look, in minutes; defaults to the whole log.
        #[serde(default)]
        minutes: Option<u32>,
    },
    /// Choose where double-clicked pattern clips and `edit_pattern` open,
    /// as the playlist's "Edit patterns in" menu does. Lasts for the session.
    SetEditPatternsIn {
        /// Where patterns open.
        editor: PatternEditorSpec,
        /// Honor `at`.
        #[serde(default)]
        scroll_to_position: Option<bool>,
    },
    /// Change the record filter for the next recording, for the session.
    SetRecordFilter {
        #[serde(default)]
        notes: Option<bool>,
        #[serde(default)]
        audio: Option<bool>,
        #[serde(default)]
        automation: Option<bool>,
        /// Snap note starts to the grid.
        #[serde(default)]
        quantize: Option<bool>,
        #[serde(default)]
        loop_takes: Option<bool>,
        /// range keeps punch_start..punch_end ticks.
        #[serde(default)]
        punch: Option<crate::view::PunchModeSpec>,
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        punch_start: Option<Tick>,
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        punch_end: Option<Tick>,
        #[serde(default)]
        count_in: Option<bool>,
        #[serde(default)]
        count_in_bars: Option<u8>,
        /// Positive moves audio takes earlier.
        #[serde(default)]
        latency_offset_us: Option<i32>,
    },
    /// Show or hide the piano roll's ghost notes, and choose which channels
    /// they leave out, as FL's ghost channels. Omitted fields keep their
    /// value. Lasts for the session.
    SetGhostNotes {
        /// Show ghost notes at all (FL: Alt+V).
        #[serde(default)]
        show: Option<bool>,
        /// Channels hidden from the ghosts; replaces the list.
        #[serde(default)]
        #[schemars(with = "Option<Vec<u32>>")]
        hidden_channels: Option<Vec<ChannelId>>,
    },
    /// Press, release or stop slots of the launch grid, or record launches
    /// into the playlist. Needs performance mode on. A press starts playback.
    Launch {
        /// What to do.
        action: LaunchAction,
        /// Playlist track id. Omitted presses or releases the whole scene,
        /// or stops every track.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        track: Option<PlaylistTrackId>,
        /// Scene row, 0 to 7. Needed to press or release.
        #[serde(default)]
        scene: Option<u8>,
        /// When a press or stop takes effect; defaults to the project's grid.
        #[serde(default)]
        quantize: Option<LaunchQuantizeSpec>,
    },
    /// Switch the app's color theme, as Settings > Appearance does. Saved
    /// for the next launch; not part of the project or its undo history.
    SetTheme {
        /// The theme to use.
        theme: ThemeSpec,
    },
    /// Start a hosted plugin again from its last state, after a crash.
    ReloadPlugin {
        /// Channel or slot.
        owner: crate::model::ProcessorOwner,
    },
    /// Choose whether plugins without a sandbox setting of their own run in
    /// their own process. Saved for the next launch; not part of the project.
    SetSandboxDefault {
        /// True sandboxes them.
        on: bool,
    },
}

/// One open project with its file, undo history, processor registry and,
/// once a library request arrives, the scanned library. Handles every
/// request kind except live ones.
pub struct Session {
    pub(super) project: Project,
    pub(super) path: Option<PathBuf>,
    pub(super) history: History,
    pub(super) dirty: bool,
    pub(super) registry: Arc<Registry>,
    pub(super) library: Option<Library>,
    /// User templates folder; `None` uses the one in the config directory.
    pub(super) templates_dir: Option<PathBuf>,
}
