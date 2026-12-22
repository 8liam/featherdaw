//! Fade gain curves, crossfades and stretch factors.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use super::config::{
    CENTS_PER_OCTAVE, CLIP_GAIN_MILLIBELS_MAX, CLIP_GAIN_MILLIBELS_MIN, CLIP_PITCH_CENTS_MAX,
    CLIP_PITCH_CENTS_MIN, DB_PER_DECADE, MILLIBELS_PER_DB, SOURCE_BPM_SCALE, STRETCH_EPSILON,
    STRETCH_RATIO_MAX, STRETCH_RATIO_MIN, STRETCH_UNITY_PPM,
};
use super::types::{AudioClipParams, ClipFades, ClipStretch, FadeCurve, StretchMode};
use crate::ids::PlaylistTrackId;
use crate::project::{Clip, ClipSource};
use crate::time::{Bpm, Tick};

/// Gain of a rising fade at `t`, from 0.0 (start) to 1.0 (end). A falling
/// fade uses the time left: `fade_gain(curve, 1.0 - t)`.
pub fn fade_gain(curve: FadeCurve, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match curve {
        FadeCurve::Linear => t,
        FadeCurve::EqualPower => (t * FRAC_PI_2).sin(),
        FadeCurve::Exponential => t * t,
        FadeCurve::Logarithmic => 1.0 - (1.0 - t) * (1.0 - t),
        FadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
    }
}

/// Linear gain of a clip gain in millibels, limited to the allowed range.
pub fn clip_gain(millibels: i16) -> f32 {
    let millibels = millibels.clamp(CLIP_GAIN_MILLIBELS_MIN, CLIP_GAIN_MILLIBELS_MAX);
    10.0_f32.powf(f32::from(millibels) / MILLIBELS_PER_DB / DB_PER_DECADE)
}

/// Gain of a clip `at` ticks after its start under `fades`, for a clip
/// `length` ticks long.
pub fn fades_gain(fades: ClipFades, at: f64, length: f64) -> f32 {
    let mut gain = 1.0;
    let fade_in = fades.fade_in.0 as f64;
    if fade_in > 0.0 && at < fade_in {
        gain *= fade_gain(fades.fade_in_curve, (at / fade_in) as f32);
    }
    let fade_out = fades.fade_out.0 as f64;
    let left = length - at;
    if fade_out > 0.0 && left < fade_out {
        gain *= fade_gain(fades.fade_out_curve, (left / fade_out) as f32);
    }
    gain
}

impl AudioClipParams {
    /// Whether the clip stretches to follow the project tempo.
    pub fn follows_tempo(&self) -> bool {
        matches!(self.stretch, ClipStretch::Tempo { .. })
    }

    /// The tempo the sample was recorded at, if known.
    pub fn source_bpm(&self) -> Option<Bpm> {
        let milli = match self.stretch {
            ClipStretch::Tempo { source_bpm_milli } => source_bpm_milli,
            ClipStretch::Off | ClipStretch::Ratio { .. } => self.source_bpm_milli,
        };
        (milli > 0).then(|| Bpm(f64::from(milli) / SOURCE_BPM_SCALE))
    }

    /// Declares the tempo the sample was recorded at. A clip that follows
    /// the project tempo restretches from it.
    pub fn set_source_bpm(&mut self, source: Bpm) {
        self.source_bpm_milli = bpm_milli(source);
        if self.follows_tempo() {
            self.stretch = ClipStretch::from_source_tempo(source);
        }
    }

    /// Changes the stretch and keeps the source tempo known.
    pub fn set_stretch(&mut self, stretch: ClipStretch) {
        if let ClipStretch::Tempo { source_bpm_milli } = self.stretch {
            self.source_bpm_milli = source_bpm_milli;
        }
        if let ClipStretch::Tempo { source_bpm_milli } = stretch {
            self.source_bpm_milli = source_bpm_milli;
        }
        self.stretch = stretch;
    }

    /// Switches following the project tempo on or off. Returns false, with
    /// nothing changed, when switching on without a known source tempo.
    pub fn set_follow_tempo(&mut self, follow: bool) -> bool {
        if follow == self.follows_tempo() {
            return true;
        }
        if !follow {
            self.set_stretch(ClipStretch::Off);
            return true;
        }
        let Some(source) = self.source_bpm() else {
            return false;
        };
        self.set_stretch(ClipStretch::from_source_tempo(source));
        true
    }

    /// Whether every setting is at its default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Speed factor of the pitch shift: 2.0 is an octave up.
    pub fn pitch_factor(&self) -> f64 {
        let cents = self
            .pitch_cents
            .clamp(CLIP_PITCH_CENTS_MIN, CLIP_PITCH_CENTS_MAX);
        2.0_f64.powf(f64::from(cents) / CENTS_PER_OCTAVE)
    }

    /// New length over original length from the stretch alone, at the
    /// project `tempo`.
    pub fn stretch_ratio(&self, tempo: Bpm) -> f64 {
        let ratio = match self.stretch {
            ClipStretch::Off => return 1.0,
            ClipStretch::Ratio { ppm } => f64::from(ppm) / f64::from(STRETCH_UNITY_PPM),
            ClipStretch::Tempo { source_bpm_milli } => {
                f64::from(source_bpm_milli) / SOURCE_BPM_SCALE / tempo.clamped().0
            }
        };
        ratio.clamp(STRETCH_RATIO_MIN, STRETCH_RATIO_MAX)
    }

    /// Linear gain of `gain_millibels`, limited to the allowed range.
    pub fn gain(&self) -> f32 {
        clip_gain(self.gain_millibels)
    }

    /// Speed the prepared audio plays at: the pitch factor, divided by the
    /// stretch ratio when the stretch resamples.
    pub fn speed(&self, tempo: Bpm) -> f64 {
        match self.stretch_mode {
            StretchMode::KeepPitch => self.pitch_factor(),
            StretchMode::Resample => self.pitch_factor() / self.stretch_ratio(tempo),
        }
    }

    /// New length over original length at the project `tempo`: the stretch
    /// ratio, divided by the pitch factor under varispeed.
    pub fn time_ratio(&self, tempo: Bpm) -> f64 {
        let ratio = self.stretch_ratio(tempo);
        if self.varispeed {
            ratio / self.pitch_factor()
        } else {
            ratio
        }
    }

    /// Length of the prepared audio over the sample length: the time
    /// ratio times the playback speed. Playback then runs `speed` times
    /// faster, so the clip keeps `time_ratio` and shifts the pitch. Under
    /// varispeed this is the stretch ratio alone, and 1.0 when the stretch
    /// also resamples.
    pub fn buffer_ratio(&self, tempo: Bpm) -> f64 {
        self.time_ratio(tempo) * self.speed(tempo)
    }

    /// Whether the clip plays its sample untouched.
    pub fn is_unprocessed(&self, tempo: Bpm) -> bool {
        !self.reverse && (self.buffer_ratio(tempo) - 1.0).abs() < STRETCH_EPSILON
    }
}

impl ClipStretch {
    /// A fixed stretch of `ratio`, limited to the allowed range. A ratio of
    /// 1.0 turns stretching off.
    pub fn from_ratio(ratio: f64) -> Self {
        let ratio = ratio.clamp(STRETCH_RATIO_MIN, STRETCH_RATIO_MAX);
        if (ratio - 1.0).abs() < STRETCH_EPSILON {
            Self::Off
        } else {
            Self::Ratio {
                ppm: (ratio * f64::from(STRETCH_UNITY_PPM)).round() as u32,
            }
        }
    }

    /// Fits a sample recorded at `source` to the project tempo.
    pub fn from_source_tempo(source: Bpm) -> Self {
        Self::Tempo {
            source_bpm_milli: bpm_milli(source),
        }
    }
}

fn bpm_milli(bpm: Bpm) -> u32 {
    (bpm.clamped().0 * SOURCE_BPM_SCALE).round() as u32
}

/// The fades `clip` plays with: its own, widened to cover overlaps with
/// other audio clips on its track. Where an earlier clip runs into a later
/// one, the earlier fades out and the later fades in over the overlap with
/// a constant power curve. Muted clips do not crossfade. `None` for clips
/// that are not audio.
pub fn clip_fades(clip: &Clip, clips: &[Clip]) -> Option<ClipFades> {
    fades_among(clip, clips)
}

/// `clip_fades` for every clip of a song. Comparing each clip with every
/// other grows with the square of the clip count; this sorts each track's
/// audio clips by start and looks only at the clips near each one.
#[derive(Debug, Default)]
pub struct ClipNeighbors {
    tracks: HashMap<PlaylistTrackId, TrackClips>,
}

/// The unmuted audio clips of one track, sorted by start.
#[derive(Debug, Default)]
struct TrackClips {
    clips: Vec<Clip>,
    longest: Tick,
}

impl ClipNeighbors {
    /// Indexes the clips that can crossfade with others.
    pub fn new(clips: &[Clip]) -> Self {
        let mut tracks: HashMap<PlaylistTrackId, TrackClips> = HashMap::new();
        for clip in clips {
            if clip.muted || !matches!(clip.source, ClipSource::Audio { .. }) {
                continue;
            }
            let track = tracks.entry(clip.track).or_default();
            track.longest = track.longest.max(clip.length);
            track.clips.push(*clip);
        }
        for track in tracks.values_mut() {
            track.clips.sort_by_key(|clip| clip.start);
        }
        Self { tracks }
    }

    /// The same as `clip_fades(clip, clips)` for the `clips` this was built
    /// from.
    pub fn fades(&self, clip: &Clip) -> Option<ClipFades> {
        let near = self
            .tracks
            .get(&clip.track)
            .map_or(&[][..], |track| track.near(clip));
        fades_among(clip, near)
    }
}

impl TrackClips {
    /// Every clip that can overlap `clip`: one that starts before it reaches
    /// it only if it starts less than the longest clip earlier.
    fn near(&self, clip: &Clip) -> &[Clip] {
        let from = clip.start.saturating_sub(self.longest);
        let end = clip.start.saturating_add(clip.length);
        let first = self.clips.partition_point(|other| other.start < from);
        let last = self.clips.partition_point(|other| other.start < end);
        self.clips.get(first..last).unwrap_or_default()
    }
}

fn fades_among(clip: &Clip, clips: &[Clip]) -> Option<ClipFades> {
    let ClipSource::Audio { audio, .. } = clip.source else {
        return None;
    };
    let mut fades = ClipFades {
        fade_in: audio.fade_in,
        fade_out: audio.fade_out,
        fade_in_curve: audio.fade_in_curve,
        fade_out_curve: audio.fade_out_curve,
    };
    if !clip.muted {
        let end = clip.start.saturating_add(clip.length);
        let neighbors = clips.iter().filter(|other| {
            other.id != clip.id
                && other.track == clip.track
                && !other.muted
                && matches!(other.source, ClipSource::Audio { .. })
        });
        for other in neighbors {
            let other_end = other.start.saturating_add(other.length);
            // `other` runs into the start of `clip`.
            if other.start < clip.start && other_end > clip.start && other_end <= end {
                let overlap = other_end.saturating_sub(clip.start);
                if overlap > fades.fade_in {
                    fades.fade_in = overlap;
                    fades.fade_in_curve = FadeCurve::EqualPower;
                }
            }
            // `clip` runs into the start of `other`.
            if clip.start < other.start && end > other.start && end <= other_end {
                let overlap = end.saturating_sub(other.start);
                if overlap > fades.fade_out {
                    fades.fade_out = overlap;
                    fades.fade_out_curve = FadeCurve::EqualPower;
                }
            }
        }
    }
    fades.fade_in = fades.fade_in.min(clip.length);
    fades.fade_out = fades.fade_out.min(clip.length);
    Some(fades)
}

/// Ticks of the clip length that one sample frame covers, scaled by the
/// stretch: for slip edits, slicing and waveform drawing.
pub fn stretched_frames(ticks: Tick, frames_per_tick: f64, time_ratio: f64) -> f64 {
    ticks.0 as f64 * frames_per_tick / time_ratio
}
