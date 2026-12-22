//! What the UI and audio threads exchange for performance mode.

use super::types::RenderClipKind;
use crate::config::{LAUNCH_LOG_SLOTS, MAX_LAUNCH_LANES};
use crate::ids::PlaylistTrackId;
use crate::project::{LaunchMode, LaunchQuantize};
use crate::time::Tick;

/// Performance mode as the audio thread sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderPerformance {
    /// Launched clips play instead of the pattern or arrangement.
    pub enabled: bool,
    /// Grid of launches that do not bring their own.
    pub quantize: LaunchQuantize,
    /// Sorted by track, then scene.
    pub slots: Vec<RenderLaunchSlot>,
}

/// A launch slot with its source resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderLaunchSlot {
    /// Playlist track.
    pub track: PlaylistTrackId,
    /// Scene row.
    pub scene: u8,
    /// Reaction to a press.
    pub mode: LaunchMode,
    /// The track is muted: the loop keeps time but starts no sound.
    pub muted: bool,
    /// What it launches.
    pub content: RenderLaunchContent,
}

/// What a launch slot plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderLaunchContent {
    /// A looping clip.
    Clip {
        /// Content.
        kind: RenderClipKind,
        /// Loop length, never zero.
        length: Tick,
    },
    /// Stops the track.
    Stop,
}

/// What a launch or release addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTarget {
    /// One slot.
    Slot {
        /// Playlist track.
        track: PlaylistTrackId,
        /// Scene row.
        scene: u8,
    },
    /// Every filled slot of a row.
    Scene(u8),
}

/// What performance mode is doing, published with the engine state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaunchState {
    /// Tracks that play or wait, in no order.
    pub lanes: [Option<LaunchLane>; MAX_LAUNCH_LANES],
    /// Finished launches. Number `n`, counted from zero, sits at
    /// `n % LAUNCH_LOG_SLOTS` until it is overwritten.
    pub ended: [LaunchSpan; LAUNCH_LOG_SLOTS],
    /// Launches finished since the engine started.
    pub ended_count: u64,
}

/// One track of the launch grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchLane {
    /// Playlist track.
    pub track: PlaylistTrackId,
    /// The slot looping now.
    pub playing: Option<LaunchPlaying>,
    /// What happens at the next boundary.
    pub queued: Option<LaunchQueued>,
}

/// A looping slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchPlaying {
    /// Scene row.
    pub scene: u8,
    /// Playhead tick of the launch.
    pub start: Tick,
    /// Playhead tick where the current pass of the loop began.
    pub pass: Tick,
    /// Loop length.
    pub length: Tick,
}

/// A launch or stop waiting for its boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchQueued {
    /// Scene row to launch, or `None` to stop the track.
    pub scene: Option<u8>,
    /// Playhead tick it takes effect.
    pub at: Tick,
}

/// A launch from start to stop, for recording into the playlist.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchSpan {
    /// Playlist track.
    pub track: PlaylistTrackId,
    /// Scene row.
    pub scene: u8,
    /// Playhead tick of the launch.
    pub start: Tick,
    /// Playhead tick of the stop.
    pub end: Tick,
    /// Loop length.
    pub length: Tick,
}

impl RenderPerformance {
    /// The slot of `track` in row `scene`. Does not allocate.
    pub fn slot(&self, track: PlaylistTrackId, scene: u8) -> Option<&RenderLaunchSlot> {
        self.slots
            .binary_search_by_key(&(track, scene), |slot| (slot.track, slot.scene))
            .ok()
            .and_then(|index| self.slots.get(index))
    }
}

impl Default for LaunchState {
    fn default() -> Self {
        Self {
            lanes: [None; MAX_LAUNCH_LANES],
            ended: [LaunchSpan::default(); LAUNCH_LOG_SLOTS],
            ended_count: 0,
        }
    }
}

impl LaunchState {
    /// The lane of `track`, if it plays or waits.
    pub fn lane(&self, track: PlaylistTrackId) -> Option<&LaunchLane> {
        self.lanes.iter().flatten().find(|lane| lane.track == track)
    }

    /// Launches finished after the first `seen`, oldest first, as far as the
    /// log still holds them.
    pub fn ended_since(&self, seen: u64) -> impl Iterator<Item = LaunchSpan> + '_ {
        let kept = self.ended_count.saturating_sub(LAUNCH_LOG_SLOTS as u64);
        (seen.max(kept)..self.ended_count)
            .map(|number| self.ended[(number % LAUNCH_LOG_SLOTS as u64) as usize])
    }
}

impl LaunchPlaying {
    /// How far the current pass is at `playhead`, 0.0 to 1.0.
    pub fn progress(&self, playhead: Tick) -> f32 {
        let elapsed = playhead.0.saturating_sub(self.pass.0) as f64;
        (elapsed / self.length.0.max(1) as f64).min(1.0) as f32
    }
}
