//! Performance mode: a grid of clips launched live. Columns are playlist
//! tracks, rows are scenes.

use serde::{Deserialize, Serialize};

use super::types::{ClipSource, Project};
use crate::config::{MAX_LAUNCH_SCENES, MIDI_DATA_MAX};
use crate::ids::PlaylistTrackId;
use crate::time::{Tick, TimeSignature, ticks_per_bar, ticks_per_signature_beat};

/// Performance mode settings and launch slots. Older files have none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Performance {
    /// Whether launched clips play instead of the pattern or arrangement.
    pub enabled: bool,
    /// When a launch or stop takes effect.
    pub quantize: LaunchQuantize,
    /// Filled slots, sorted by track, then scene.
    pub slots: Vec<LaunchSlot>,
}

/// The grid a launch waits for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantize {
    /// At once.
    Off,
    /// The next beat.
    Beat,
    /// The next bar.
    #[default]
    Bar,
    /// The next even bar.
    TwoBars,
    /// The next fourth bar.
    FourBars,
}

/// What pressing and releasing a slot does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchMode {
    /// A press starts the clip from its beginning. It loops until something
    /// else stops it.
    #[default]
    Trigger,
    /// The clip loops while the slot is held and stops on release.
    Gate,
    /// A press starts the clip, the next press stops it.
    Toggle,
}

/// One filled cell of the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchSlot {
    /// Playlist track the slot plays on. A track plays one slot at a time.
    pub track: PlaylistTrackId,
    /// Scene row, below `MAX_LAUNCH_SCENES`.
    pub scene: u8,
    /// What launching does.
    pub content: LaunchContent,
    /// How the slot reacts to a press.
    #[serde(default)]
    pub mode: LaunchMode,
    /// MIDI key that presses the slot while performance mode is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
}

/// What a launch slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchContent {
    /// Loops a pattern or audio clip.
    Clip {
        /// A pattern or audio source, never automation.
        source: ClipSource,
        /// Loop length. `None` follows the pattern's length, or the audio's
        /// rounded to whole beats.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        length: Option<Tick>,
    },
    /// Stops the track.
    Stop,
}

impl Performance {
    /// Whether nothing was ever set up, so files can leave it out.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The slot of `track` in row `scene`.
    pub fn slot(&self, track: PlaylistTrackId, scene: u8) -> Option<&LaunchSlot> {
        self.slots
            .binary_search_by_key(&(track, scene), LaunchSlot::cell)
            .ok()
            .and_then(|index| self.slots.get(index))
    }

    /// The slot a MIDI key presses.
    pub fn slot_of_key(&self, key: u8) -> Option<&LaunchSlot> {
        self.slots.iter().find(|slot| slot.key == Some(key))
    }
}

impl LaunchSlot {
    /// Sort key and address of the slot.
    pub fn cell(&self) -> (PlaylistTrackId, u8) {
        (self.track, self.scene)
    }

    /// Whether the slot sits in the grid, its key is a MIDI key, and its track
    /// and source exist.
    pub fn is_valid(&self, project: &Project) -> bool {
        let source_exists = match self.content {
            LaunchContent::Clip {
                length: Some(Tick::ZERO),
                ..
            } => false,
            LaunchContent::Clip { source, .. } => match source {
                ClipSource::Pattern { pattern, .. } => project.pattern(pattern).is_some(),
                ClipSource::Audio { channel, .. } => project.channel(channel).is_some(),
                ClipSource::Automation { .. } => false,
            },
            LaunchContent::Stop => true,
        };
        source_exists
            && self.scene < MAX_LAUNCH_SCENES
            && self.key.is_none_or(|key| key <= MIDI_DATA_MAX)
            && project.track(self.track).is_some()
    }
}

impl LaunchQuantize {
    /// Every choice, finest first.
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::Beat,
        Self::Bar,
        Self::TwoBars,
        Self::FourBars,
    ];

    /// Grid spacing in ticks; `None` when off.
    pub fn ticks(self, signature: TimeSignature) -> Option<Tick> {
        let bars = |count: u64| Tick(ticks_per_bar(signature).0 * count);
        match self {
            Self::Off => None,
            Self::Beat => Some(ticks_per_signature_beat(signature)),
            Self::Bar => Some(bars(1)),
            Self::TwoBars => Some(bars(2)),
            Self::FourBars => Some(bars(4)),
        }
    }
}
