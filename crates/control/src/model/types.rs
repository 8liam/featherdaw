//! Wire forms of model enums whose own serde shape is not friendly to clients.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, ClipId, EffectSlotId, MixerTrackIndex};

/// The project item that owns a processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "owner", rename_all = "snake_case")]
pub enum ProcessorOwner {
    /// An instrument channel.
    Channel {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// An effect slot on a mixer track.
    Effect {
        /// Effect slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
}

/// What plays an audio file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SampleTargetSpec {
    /// Audio clip id; only this clip changes.
    Clip(#[schemars(with = "u64")] ClipId),
    /// Id of a channel that plays an audio file.
    Channel(#[schemars(with = "u32")] ChannelId),
}

/// What an envelope drives; values are knob positions 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum AutomationTargetSpec {
    /// Channel volume.
    ChannelVolume {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Channel pan.
    ChannelPan {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Channel pitch.
    ChannelPitch {
        /// Channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Mixer track volume.
    MixerVolume {
        /// Mixer track; 0 is master.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// Mixer track pan.
    MixerPan {
        /// Mixer track; 0 is master.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// Level of an existing send, 0 to 2 gain.
    SendLevel {
        /// Sending track.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        /// Receiving track.
        #[schemars(with = "u16")]
        to: MixerTrackIndex,
    },
    /// Effect slot wet mix.
    EffectMix {
        /// Slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// Effect slot on (from 0.5) or off; fades.
    EffectEnabled {
        /// Slot id.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
    /// A parameter of an instrument or effect.
    ProcessorParam {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Parameter id from get_processor_params.
        param: u32,
    },
    /// Song tempo: knob 0 is 60 bpm, 1 is 180 bpm.
    Tempo,
}

/// Shape of the automation segment that starts at a point.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CurveSpec {
    /// One curve; tension bends it, zero tension is a straight line.
    #[default]
    Single,
    /// Keeps the start value until the next point.
    Hold,
    /// S-curve that eases in and out.
    Smooth,
    /// Equal steps; tension sets how many.
    Stairs,
    /// S-curve; tension bends it.
    Double,
    /// Square wave; tension sets pulses.
    Pulse,
}

/// How a note glides in pitch (FL's Slide and Porta flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GlideSpec {
    /// A plain note.
    #[default]
    Off,
    /// Bends the notes already sounding on the channel to this key over the
    /// channel's slide_ms (Thump and Synth; samplers play it as a portamento).
    Slide,
    /// Glides from the channel's previous key over its slide_ms (samplers,
    /// Thump and Synth).
    Portamento,
}

/// How MIDI input finds the channels that carry one note each (MPE).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MpeModeSpec {
    /// Zones the controller announces.
    Auto,
    /// Never.
    Off,
    /// Master channel 1, members up from 2.
    Lower,
    /// Master channel 16, members down from 15.
    Upper,
}

/// What a time marker does when song playback reaches it (FL's marker
/// menu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkerActionSpec {
    /// Only names a point.
    #[default]
    None,
    /// Song playback jumps to the next marker.
    Skip,
    /// Song playback stops on the marker.
    Pause,
}

/// Transport play mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlayModeSpec {
    /// Loop the selected pattern.
    Pattern,
    /// Play the playlist.
    Song,
}

/// A window area of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PanelSpec {
    /// Song arrangement.
    Playlist,
    /// Channel rack and step sequencer.
    ChannelRack,
    /// Note editor for the selected channel.
    PianoRoll,
    /// Mixer.
    Mixer,
    /// Sample browser.
    Browser,
    /// Audio editor: waveform, selection edits, save as a new WAV.
    AudioEditor,
    /// Launch grid of performance mode.
    Performance,
    /// Pitch editor: the notes of one voice, moved and tuned by hand.
    PitchEditor,
}

/// The app's color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSpec {
    /// Neutral dark panels, the default.
    Dark,
    /// Light panels with dark text.
    Light,
    /// Slate panels.
    Classic,
    /// Deep teal panels.
    Lagoon,
    /// Dark or Light, following the operating system while the app runs.
    System,
}

/// Where the playlist opens patterns, as FL Studio's "Edit patterns in".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PatternEditorSpec {
    /// The piano roll for patterns with piano roll notes, else the channel
    /// rack.
    #[default]
    Automatic,
    /// Always the channel rack.
    ChannelRack,
    /// Always the piano roll.
    PianoRoll,
}

/// What a playlist track is set up for, as FL Studio's Track Mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrackModeSpec {
    /// Any clip type.
    #[default]
    Normal,
    /// Audio recording and audio clips.
    Audio,
    /// An instrument played from the track.
    Instrument,
}

/// Chop grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum ChopGridSpec {
    Bar,
    Beat,
    Step,
}

/// Channel button icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum ChannelIconSpec {
    Keys,
    Sample,
    Drums,
    Synth,
    Voice,
    Fx,
    Steps,
    Star,
    None,
}

/// Shape of an audio clip fade, as FL Studio's fade curve options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FadeCurveSpec {
    /// Straight line.
    #[default]
    Linear,
    /// Constant power; what automatic crossfades use.
    EqualPower,
    /// Starts slow and ends fast.
    Exponential,
    /// Starts fast and ends slow.
    Logarithmic,
    /// Slow at both ends.
    SCurve,
}

/// Time stretch of an audio clip. The pitch stays the same.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ClipStretchSpec {
    /// Original speed.
    #[default]
    Off,
    /// A fixed ratio: new length over original length, 0.25 to 4.
    Ratio {
        /// 2.0 doubles the length.
        ratio: f64,
    },
    /// Fit a sample recorded at `source_bpm` to the project tempo.
    Tempo {
        /// Tempo the sample was recorded at.
        source_bpm: f64,
    },
}

/// How an audio clip's stretch changes its sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StretchModeSpec {
    /// Time stretch that keeps the pitch.
    #[default]
    KeepPitch,
    /// Resampling: a longer clip plays slower and lower, like tape.
    Resample,
}

/// WAV sample format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BitDepthSpec {
    /// 16-bit integer.
    #[default]
    Pcm16,
    /// 24-bit integer.
    Pcm24,
    /// 32-bit float. WAV only.
    Float32,
}

/// Render file format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AudioFormatSpec {
    /// Uncompressed WAV.
    #[default]
    Wav,
    /// FLAC, pcm16 or pcm24.
    Flac,
    /// MP3, CBR, up to 48 kHz.
    Mp3,
    /// Ogg Vorbis.
    Ogg,
}

/// Sound past the end of a render.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TailSpec {
    /// One second tail.
    #[default]
    Leave,
    /// Stop exactly at the end.
    Cut,
    /// Tail mixed onto the start, for loops.
    Wrap,
}

/// Level after rendering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LevelSpec {
    /// As rendered.
    #[default]
    Off,
    /// Sample peak to `ceiling_dbfs`.
    Normalize {
        /// dBFS, -60 to 0.
        #[serde(default)]
        ceiling_dbfs: f32,
    },
    /// Gain toward BS.1770 loudness, capped by the true-peak ceiling.
    Loudness {
        /// LUFS, -70 to 0.
        lufs: f32,
        /// dBTP, -20 to 0.
        #[serde(default = "default_true_peak_ceiling")]
        true_peak_dbtp: f32,
    },
}

fn default_true_peak_ceiling() -> f32 {
    crate::config::DEFAULT_TRUE_PEAK_CEILING_DBTP
}

/// Stretch of the song to render.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RangeSpec {
    /// The whole song.
    #[default]
    Song,
    /// The playlist loop region.
    LoopRegion,
    /// A stretch given in ticks (96 per quarter note).
    Ticks {
        /// First tick rendered.
        #[schemars(with = "u64")]
        start: studio_core::Tick,
        /// First tick after the render.
        #[schemars(with = "u64")]
        end: studio_core::Tick,
    },
}

/// Whether a processor plays notes or processes audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProcessorKindSpec {
    /// Plays notes on an instrument channel.
    Instrument,
    /// Processes audio in a mixer insert slot.
    Effect,
}

/// The unit of a numeric processor parameter. Values are always sent in
/// these plain units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ParamUnitSpec {
    /// Decibels.
    Db,
    /// Hertz.
    Hz,
    /// Milliseconds.
    Ms,
    /// A fraction from 0 to 1, shown as 0 to 100%: send 0.6 for 60%.
    Percent,
    /// Semitones.
    Semitones,
}

/// A template that ships with the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinTemplateSpec {
    /// No channels and no effects.
    Empty,
    /// The default channels with a limiter on the master.
    Basic,
    /// 140 BPM drums and bass.
    Trap,
    /// 124 BPM four-on-the-floor drums and bass.
    House,
    /// 90 BPM swung drums and bass.
    HipHop,
}

/// Which template a new project starts from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TemplateSpec {
    /// A built-in template.
    Builtin {
        /// Template id, from list_templates.
        name: BuiltinTemplateSpec,
    },
    /// A template saved with save_template.
    User {
        /// Template name, from list_templates.
        name: String,
    },
}

/// One built-in template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TemplateView {
    /// Id to pass to new_from_template.
    pub id: BuiltinTemplateSpec,
    /// Name shown in File > New from template.
    pub name: String,
}
