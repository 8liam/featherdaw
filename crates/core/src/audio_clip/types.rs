//! Audio clip settings stored in the project.

use serde::{Deserialize, Serialize};

use crate::time::Tick;

/// Shape of a fade. Every curve rises from silence at 0 to full level at 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeCurve {
    /// Straight line.
    #[default]
    Linear,
    /// Constant power: a crossfade of two equal signals keeps its level.
    EqualPower,
    /// Starts slow and ends fast.
    Exponential,
    /// Starts fast and ends slow.
    Logarithmic,
    /// Slow at both ends.
    SCurve,
}

/// How an audio clip's length relates to its sample.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipStretch {
    /// Plays at the original speed.
    #[default]
    Off,
    /// New length over original length, in parts per million.
    Ratio {
        /// 1_000_000 keeps the length.
        ppm: u32,
    },
    /// Fits a sample recorded at `source_bpm_milli / 1000` BPM to the
    /// project tempo.
    Tempo {
        /// Source tempo in thousandths of a BPM.
        source_bpm_milli: u32,
    },
}

/// How an audio clip's stretch changes its sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StretchMode {
    /// Time stretch that keeps the pitch.
    #[default]
    KeepPitch,
    /// Resampling: a longer clip plays slower and lower, like tape.
    Resample,
}

/// Fades, stretch and pitch of one audio clip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioClipParams {
    /// Fade in length from the clip start.
    #[serde(skip_serializing_if = "is_zero_tick")]
    pub fade_in: Tick,
    /// Fade out length before the clip end.
    #[serde(skip_serializing_if = "is_zero_tick")]
    pub fade_out: Tick,
    /// Shape of the fade in.
    #[serde(skip_serializing_if = "is_linear")]
    pub fade_in_curve: FadeCurve,
    /// Shape of the fade out.
    #[serde(skip_serializing_if = "is_linear")]
    pub fade_out_curve: FadeCurve,
    /// Pitch shift in cents that keeps the length.
    #[serde(skip_serializing_if = "is_zero_cents")]
    pub pitch_cents: i16,
    /// Length change that keeps the pitch.
    #[serde(skip_serializing_if = "is_unstretched")]
    pub stretch: ClipStretch,
    /// Plays the sample backwards.
    #[serde(skip_serializing_if = "is_false")]
    pub reverse: bool,
    /// Tape-style pitch: the shift also changes the speed, so +1200 cents
    /// plays twice as fast and an octave up.
    #[serde(skip_serializing_if = "is_false")]
    pub varispeed: bool,
    /// Clip gain in millibels (hundredths of a dB), applied with the fades.
    #[serde(skip_serializing_if = "is_zero_gain")]
    pub gain_millibels: i16,
    /// Whether the stretch keeps the pitch or resamples.
    #[serde(skip_serializing_if = "is_keep_pitch")]
    pub stretch_mode: StretchMode,
    /// Tempo the sample was recorded at, in thousandths of a BPM; 0 when
    /// unknown. Kept while the clip does not follow the project tempo, so
    /// following can be switched back on.
    #[serde(skip_serializing_if = "is_unknown_tempo")]
    pub source_bpm_milli: u32,
}

/// The fades an audio clip plays with, after crossfades with its neighbors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ClipFades {
    /// Fade in length.
    pub fade_in: Tick,
    /// Fade out length.
    pub fade_out: Tick,
    /// Fade in shape.
    pub fade_in_curve: FadeCurve,
    /// Fade out shape.
    pub fade_out_curve: FadeCurve,
}

fn is_linear(curve: &FadeCurve) -> bool {
    *curve == FadeCurve::Linear
}

fn is_zero_cents(cents: &i16) -> bool {
    *cents == 0
}

fn is_unstretched(stretch: &ClipStretch) -> bool {
    *stretch == ClipStretch::Off
}

fn is_zero_gain(gain: &i16) -> bool {
    *gain == 0
}

fn is_keep_pitch(mode: &StretchMode) -> bool {
    *mode == StretchMode::KeepPitch
}

fn is_unknown_tempo(milli: &u32) -> bool {
    *milli == 0
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

fn is_zero_tick(tick: &Tick) -> bool {
    *tick == Tick::ZERO
}
