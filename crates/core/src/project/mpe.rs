//! How MIDI input reads MPE (MIDI Polyphonic Expression) controllers.

use serde::{Deserialize, Serialize};

use crate::config::{MPE_BEND_RANGE_DEFAULT, MPE_BEND_RANGE_MAX, MPE_MEMBERS_MAX};

/// Which MIDI channels carry one note each.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MpeMode {
    /// The zones the controller announces with an MPE Configuration
    /// Message; none until it sends one.
    #[default]
    Auto,
    /// Never: every channel is ordinary MIDI.
    Off,
    /// The lower zone: channel 1 is the master, members go up from 2.
    Lower,
    /// The upper zone: channel 16 is the master, members go down from 15.
    Upper,
}

impl MpeMode {
    /// Every mode, in menu order.
    pub const ALL: [Self; 4] = [Self::Auto, Self::Off, Self::Lower, Self::Upper];
}

/// The project's MPE input setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MpeSettings {
    /// How zones are found.
    pub mode: MpeMode,
    /// Member channels of a manual zone, 1 to `MPE_MEMBERS_MAX`.
    pub members: u8,
    /// Semitones a full member channel bend moves a note, 1 to
    /// `MPE_BEND_RANGE_MAX`. In `Auto` the controller can change it.
    pub bend_range: u8,
}

impl Default for MpeSettings {
    fn default() -> Self {
        Self {
            mode: MpeMode::Auto,
            members: MPE_MEMBERS_MAX,
            bend_range: MPE_BEND_RANGE_DEFAULT,
        }
    }
}

impl MpeSettings {
    /// Whether every field holds its default, so files can leave it out.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether both numbers are in range.
    pub fn is_valid(&self) -> bool {
        (1..=MPE_MEMBERS_MAX).contains(&self.members)
            && (1..=MPE_BEND_RANGE_MAX).contains(&self.bend_range)
    }
}
