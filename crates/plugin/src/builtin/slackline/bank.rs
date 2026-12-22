//! Slackline's saved curves: 36 time and 36 volume slots. The blob is JSON
//! and holds only the slots that differ from the factory bank, so an empty
//! blob is the factory bank.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::config::{SLACKLINE_ID, SLOT_COUNT};
use super::curve::{CurvePoint, clean};
use super::factory_curves::{time_curves, volume_curves};
use crate::error::PluginError;
use crate::state::{ProcessorId, StateBlob};

/// Which envelope a slot belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lane {
    /// Where playback reads: 1 is live, and 0 is one whole cycle back. A flat
    /// line plays at normal speed, a falling one slows down, stops or
    /// reverses, and a step down repeats.
    #[default]
    Time,
    /// Gain, 0 to 1.
    Volume,
}

/// Format written into the blob.
const FORMAT_VERSION: u32 = 1;

/// Every slot of one instance.
#[derive(Debug, Clone, PartialEq)]
pub struct SlacklineBank {
    time: Vec<Vec<CurvePoint>>,
    volume: Vec<Vec<CurvePoint>>,
}

/// The slots that differ from the factory bank, by index from 0.
#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    version: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    time: BTreeMap<usize, Vec<CurvePoint>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    volume: BTreeMap<usize, Vec<CurvePoint>>,
}

impl Default for SlacklineBank {
    fn default() -> Self {
        Self::factory()
    }
}

impl SlacklineBank {
    /// The factory bank. Projects save only their changes to it, so its
    /// curves can never change.
    pub fn factory() -> Self {
        Self {
            time: time_curves(),
            volume: volume_curves(),
        }
    }

    /// Reads a saved bank. Bad points are cleaned up, and a curve with too
    /// few left keeps the factory one.
    pub fn from_blob(blob: &StateBlob) -> Result<Self, PluginError> {
        let mut bank = Self::factory();
        if blob.0.is_empty() {
            return Ok(bank);
        }
        let saved: Saved =
            serde_json::from_slice(&blob.0).map_err(|error| PluginError::InvalidState {
                id: ProcessorId::new(SLACKLINE_ID),
                reason: format!("expected slackline curves: {error}"),
            })?;
        for (lane, slots) in [(Lane::Time, saved.time), (Lane::Volume, saved.volume)] {
            for (slot, points) in slots {
                bank.set(lane, slot, points);
            }
        }
        Ok(bank)
    }

    /// The blob that saves this bank; the factory bank saves as empty.
    pub fn to_blob(&self) -> StateBlob {
        let factory = Self::factory();
        if *self == factory {
            return StateBlob::default();
        }
        let changed = |lane| {
            self.slots(lane)
                .iter()
                .zip(factory.slots(lane))
                .enumerate()
                .filter(|(_, (mine, factory))| mine != factory)
                .map(|(slot, (mine, _))| (slot, mine.clone()))
                .collect()
        };
        let saved = Saved {
            version: FORMAT_VERSION,
            time: changed(Lane::Time),
            volume: changed(Lane::Volume),
        };
        // Vectors of finite numbers always serialize.
        StateBlob(serde_json::to_vec(&saved).unwrap_or_default())
    }

    /// Every curve of `lane`, in slot order.
    pub fn slots(&self, lane: Lane) -> &[Vec<CurvePoint>] {
        match lane {
            Lane::Time => &self.time,
            Lane::Volume => &self.volume,
        }
    }

    /// Replaces the curve of slot `index` (from 0), cleaned up as on load.
    /// Returns false, changing nothing, for an index past the bank or a
    /// curve with fewer than two usable points.
    pub fn set(&mut self, lane: Lane, index: usize, points: Vec<CurvePoint>) -> bool {
        let slots = match lane {
            Lane::Time => &mut self.time,
            Lane::Volume => &mut self.volume,
        };
        let (Some(slot), Some(points)) = (slots.get_mut(index), clean(points)) else {
            return false;
        };
        *slot = points;
        true
    }

    /// Puts the factory curve back in slot `index` of `lane`.
    pub fn restore(&mut self, lane: Lane, index: usize) -> bool {
        let factory = Self::factory();
        factory
            .slots(lane)
            .get(index)
            .is_some_and(|points| self.set(lane, index, points.clone()))
    }
}

const _: () = assert!(SLOT_COUNT <= u8::MAX as usize);
