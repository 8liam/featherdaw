//! One playing sample.

use std::sync::Arc;

use studio_core::{
    FadeCurve, PlaylistTrackId, RenderClipAudio, SampleBuffer, StereoPeak, fade_gain,
};
use studio_utils::gain::pan_law;

use crate::config::{CENTS_PER_SEMITONE, OUTPUT_CHANNELS, SEMITONES_PER_OCTAVE};
use crate::mixer::smoothing::Smoothed;

/// Why a voice was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VoiceOrigin {
    /// A scheduled pattern note.
    Note,
    /// A `NoteOn` command, ended by `NoteOff`.
    Live,
    /// A playlist audio clip. `audio` leaves out the buffer index.
    Clip {
        start: u64,
        offset_frames: u64,
        audio: RenderClipAudio,
    },
    /// The browser preview.
    Preview,
}

/// Everything needed to start a voice.
pub(crate) struct VoiceStart {
    pub(crate) buffer: Arc<SampleBuffer>,
    pub(crate) origin: VoiceOrigin,
    /// Playlist track that launched it in performance mode.
    pub(crate) owner: Option<PlaylistTrackId>,
    pub(crate) channel: u32,
    pub(crate) key: u8,
    /// Buffer frame to start at.
    pub(crate) position: f64,
    /// Buffer frames per output frame.
    pub(crate) step: f64,
    pub(crate) velocity: f32,
    pub(crate) note_pan: f32,
    /// Output frames until the release starts. `None` waits for a release.
    pub(crate) release_in: Option<u64>,
    /// Portamento from the previous note's pitch, if any.
    pub(crate) glide: Option<VoiceGlide>,
    /// Fades of a playlist audio clip.
    pub(crate) envelope: Option<ClipEnvelope>,
}

/// A pitch glide at the start of a voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VoiceGlide {
    /// Speed factor the voice starts at: the previous key's pitch over this
    /// one's.
    pub(crate) from: f64,
    /// Output frames until it reaches its own pitch.
    pub(crate) frames: u32,
}

/// Fade in and fade out of a playlist audio clip, in output frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ClipEnvelope {
    /// Frames since the clip start.
    pub(crate) played: f64,
    /// Frames from the clip start to its end.
    pub(crate) length: f64,
    pub(crate) fade_in: f64,
    pub(crate) fade_out: f64,
    pub(crate) fade_in_curve: FadeCurve,
    pub(crate) fade_out_curve: FadeCurve,
    /// Linear clip gain.
    pub(crate) gain: f32,
}

impl ClipEnvelope {
    /// Gain of the current frame, then steps one frame on.
    fn next_gain(&mut self) -> f32 {
        let mut gain = self.gain;
        if self.fade_in > 0.0 && self.played < self.fade_in {
            gain *= fade_gain(self.fade_in_curve, (self.played / self.fade_in) as f32);
        }
        let left = self.length - self.played;
        if self.fade_out > 0.0 && left < self.fade_out {
            gain *= fade_gain(self.fade_out_curve, (left / self.fade_out) as f32);
        }
        self.played += 1.0;
        gain
    }

    /// Whether a clip starting at buffer frame `position` cuts into sounding
    /// audio with no fade of its own to hide it. A clip that plays its
    /// sample from the start keeps its attack.
    fn cuts_in(&self, position: f64) -> bool {
        let fades_from_silence = self.fade_in > 0.0 && self.played <= 0.0;
        position > 0.0 && !fades_from_silence
    }

    fn stretch(&mut self, ratio: f64) {
        self.played *= ratio;
        self.length *= ratio;
        self.fade_in *= ratio;
        self.fade_out *= ratio;
    }
}

/// A sampler voice.
pub(crate) struct Voice {
    pub(crate) buffer: Arc<SampleBuffer>,
    pub(crate) origin: VoiceOrigin,
    /// Playlist track that launched it in performance mode.
    pub(crate) owner: Option<PlaylistTrackId>,
    pub(crate) channel: u32,
    pub(crate) key: u8,
    pub(crate) velocity: f32,
    pub(crate) note_pan: f32,
    /// Set by the owner to pick a voice to steal. Lower is older.
    pub(crate) age: u64,
    pub(crate) release_in: Option<u64>,
    /// Frames of fade left once released.
    fade_left: Option<u32>,
    fade_frames: u32,
    /// Frames of declick fade left at the start.
    attack_left: u32,
    position: f64,
    step: f64,
    /// Speed factor from the channel's pitch offset.
    pub(crate) bend: f64,
    /// Speed factor of a portamento glide, 1.0 once it has arrived.
    glide: f64,
    /// Factor `glide` is multiplied by each frame.
    glide_rate: f64,
    glide_left: u32,
    envelope: Option<ClipEnvelope>,
    left: Smoothed,
    right: Smoothed,
    finished: bool,
}

/// Playback speed of `key` for a sample recorded at `root_key`.
pub(crate) fn pitch_ratio(key: u8, root_key: u8) -> f64 {
    2.0_f64.powf((f64::from(key) - f64::from(root_key)) / SEMITONES_PER_OCTAVE)
}

/// The playback-rate ratio of a detune in cents.
pub(crate) fn cents_ratio(cents: f32) -> f64 {
    2.0_f64.powf(f64::from(cents) / (SEMITONES_PER_OCTAVE * CENTS_PER_SEMITONE))
}

/// Left and right gain of a voice: channel volume, then one constant-power pan
/// for note and channel pan together.
pub(crate) fn voice_gains(volume: f32, pan: f32) -> (f32, f32) {
    let (left, right) = pan_law(pan);
    (left * volume, right * volume)
}

impl Voice {
    pub(crate) fn new(start: VoiceStart, fade_frames: u32) -> Self {
        let (glide, glide_rate, glide_left) = match start.glide {
            Some(VoiceGlide { from, frames }) if frames > 0 && from > 0.0 && from.is_finite() => {
                (from, from.powf(-1.0 / f64::from(frames)), frames)
            }
            _ => (1.0, 1.0, 0),
        };
        let fade_frames = fade_frames.max(1);
        // The frame at gain 1.0 is the first one after the fade.
        let attack_left = if start
            .envelope
            .is_some_and(|clip| clip.cuts_in(start.position))
        {
            fade_frames - 1
        } else {
            0
        };
        Self {
            buffer: start.buffer,
            origin: start.origin,
            owner: start.owner,
            channel: start.channel,
            key: start.key,
            velocity: start.velocity,
            note_pan: start.note_pan,
            age: 0,
            release_in: start.release_in,
            fade_left: None,
            fade_frames,
            attack_left,
            position: start.position,
            step: start.step,
            bend: 1.0,
            glide,
            glide_rate,
            glide_left,
            envelope: start.envelope,
            left: Smoothed::default(),
            right: Smoothed::default(),
            finished: false,
        }
    }

    pub(crate) fn finished(&self) -> bool {
        self.finished
    }

    pub(crate) fn released(&self) -> bool {
        self.fade_left.is_some() || self.finished
    }

    /// Starts the declick fade.
    pub(crate) fn release(&mut self) {
        self.fade_left.get_or_insert(self.fade_frames);
    }

    /// Sets the gains without a ramp, for a voice that has not played yet.
    pub(crate) fn snap_gains(&mut self, (left, right): (f32, f32)) {
        self.left.snap(left * self.velocity);
        self.right.snap(right * self.velocity);
    }

    /// Ramps to new gains.
    pub(crate) fn set_gains(&mut self, (left, right): (f32, f32), ramp: u32) {
        self.left.set_target(left * self.velocity, ramp);
        self.right.set_target(right * self.velocity, ramp);
    }

    /// Rescales the time left when the tempo changes.
    pub(crate) fn stretch(&mut self, ratio: f64) {
        // Preview and live voices are not tied to the tempo.
        if matches!(self.origin, VoiceOrigin::Note | VoiceOrigin::Clip { .. })
            && let Some(frames) = &mut self.release_in
        {
            *frames = (*frames as f64 * ratio).round() as u64;
        }
        if let Some(envelope) = &mut self.envelope {
            envelope.stretch(ratio);
        }
    }

    /// Adds interleaved stereo into `out` and returns the loudest values added.
    pub(crate) fn render(&mut self, out: &mut [f32]) -> StereoPeak {
        let mut peak = StereoPeak::default();
        if self.finished {
            return peak;
        }
        let frames = self.buffer.frames;
        let data = &self.buffer.data;
        let Some(first) = data.get(..frames) else {
            self.finished = true;
            return peak;
        };
        // Mono plays the same plane on both sides.
        let second = data.get(frames..frames * 2).unwrap_or(first);
        let second = if self.buffer.channels > 1 {
            second
        } else {
            first
        };

        // Where the declick starts when a clip outlasts its audio: it takes
        // effect a frame later and reaches silence on the last one.
        let audio_end = frames as f64 - self.step * self.bend * f64::from(self.fade_frames + 1);

        for frame in out.as_chunks_mut::<OUTPUT_CHANNELS>().0 {
            if self.release_in == Some(0) {
                self.release_in = None;
                // Not `self.release()`: the sample data is borrowed.
                self.fade_left.get_or_insert(self.fade_frames);
            }
            let mut fade = 1.0;
            if let Some(left) = &mut self.fade_left {
                if *left == 0 {
                    self.finished = true;
                    break;
                }
                *left -= 1;
                fade = *left as f32 / self.fade_frames as f32;
            }
            if let Some(envelope) = &mut self.envelope {
                fade *= envelope.next_gain();
                if self.attack_left > 0 {
                    fade *= 1.0 - self.attack_left as f32 / self.fade_frames as f32;
                    self.attack_left -= 1;
                }
                // A clip that ends with its audio plays on to the last
                // frame, so back to back loops stay seamless.
                if self.position >= audio_end
                    && self
                        .release_in
                        .is_some_and(|left| left > u64::from(self.fade_frames))
                {
                    self.fade_left.get_or_insert(self.fade_frames);
                }
            }
            let index = self.position as usize;
            if index >= frames {
                self.finished = true;
                break;
            }
            let blend = (self.position - index as f64) as f32;
            let next = index + 1;
            let read = |plane: &[f32]| {
                let a = plane[index];
                let b = if next < frames { plane[next] } else { 0.0 };
                a + (b - a) * blend
            };
            let left = read(first) * self.left.tick() * fade;
            let right = read(second) * self.right.tick() * fade;
            frame[0] += left;
            frame[1] += right;
            peak.left = peak.left.max(left.abs());
            peak.right = peak.right.max(right.abs());
            self.position += self.step * self.bend * self.glide;
            if self.glide_left > 0 {
                self.glide_left -= 1;
                self.glide = if self.glide_left == 0 {
                    1.0
                } else {
                    self.glide * self.glide_rate
                };
            }
            if let Some(remaining) = &mut self.release_in {
                *remaining -= 1;
            }
        }
        peak
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_octave_doubles_the_speed() {
        assert!((pitch_ratio(72, 60) - 2.0).abs() < 1e-12);
        assert!((pitch_ratio(48, 60) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn interpolates_between_frames() {
        let buffer = Arc::new(SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames: 3,
            data: vec![0.0, 1.0, 0.0].into_boxed_slice(),
        });
        let mut voice = Voice::new(
            VoiceStart {
                buffer,
                origin: VoiceOrigin::Note,
                owner: None,
                channel: 0,
                key: 60,
                position: 0.0,
                step: 0.5,
                velocity: 1.0,
                note_pan: 0.0,
                release_in: None,
                glide: None,
                envelope: None,
            },
            4,
        );
        voice.snap_gains((1.0, 1.0));
        let mut out = [0.0; 16];
        voice.render(&mut out);
        let left: Vec<f32> = out.iter().step_by(2).copied().collect();
        assert_eq!(left, [0.0, 0.5, 1.0, 0.5, 0.0, 0.0, 0.0, 0.0]);
        assert!(voice.finished());
    }

    #[test]
    fn a_glide_starts_at_the_old_pitch_and_arrives() {
        let buffer = Arc::new(SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames: 1_000,
            data: vec![0.0; 1_000].into_boxed_slice(),
        });
        let mut voice = Voice::new(
            VoiceStart {
                buffer,
                origin: VoiceOrigin::Note,
                owner: None,
                channel: 0,
                key: 72,
                position: 0.0,
                step: 1.0,
                velocity: 1.0,
                note_pan: 0.0,
                release_in: None,
                glide: Some(VoiceGlide {
                    from: 0.5,
                    frames: 10,
                }),
                envelope: None,
            },
            4,
        );
        assert!((voice.glide - 0.5).abs() < 1e-12);
        let mut out = [0.0; 2 * 5];
        voice.render(&mut out);
        assert!(voice.glide > 0.5 && voice.glide < 1.0, "{}", voice.glide);
        let mut out = [0.0; 2 * 10];
        voice.render(&mut out);
        assert_eq!(voice.glide, 1.0);
        // Five frames at rising speeds from 0.5, then the rest.
        assert!(voice.position > 5.0 * 0.5 && voice.position < 15.0);
    }
}
