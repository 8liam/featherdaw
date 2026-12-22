//! What an FL Studio project reads into, before and after conversion.

use std::collections::BTreeMap;
use std::path::PathBuf;

use studio_core::{Project, SampleId};

/// An FL Studio project converted to a FeatherDAW project.
#[derive(Debug, Clone, PartialEq)]
pub struct FlpImport {
    /// The converted project. It has no file yet: save it as `.osp`.
    pub project: Project,
    /// What did not carry over, one line each, for the user.
    pub warnings: Vec<String>,
    /// Samples whose files were not found.
    pub missing_samples: Vec<SampleId>,
}

/// Why an FL Studio project could not be read at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FlpError {
    /// The file does not start with an FL Studio header.
    #[error("not an FL Studio project (no FLhd header)")]
    NotFlp,
    /// The header is cut short.
    #[error("the FL Studio header is truncated")]
    TruncatedHeader,
    /// The header holds no event data chunk.
    #[error("the FL Studio project has no event data (no FLdt chunk)")]
    NoData,
}

/// The FL version that saved a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FlVersion(pub u32, pub u32, pub u32);

/// One raw event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event<'a> {
    /// Ids below 192: the payload widened to 32 bits.
    Value(u8, u32),
    /// Ids from 192: the raw payload.
    Data(u8, &'a [u8]),
}

/// The events of a file plus what went wrong while reading them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RawFile<'a> {
    /// Ticks per quarter note.
    pub ppq: u16,
    /// Events in file order.
    pub events: Vec<Event<'a>>,
    /// Whether the data ended in the middle of an event or chunk.
    pub truncated: bool,
}

/// A channel as FL saved it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FlChannel {
    pub iid: u16,
    pub kind: u8,
    pub enabled: Option<bool>,
    pub name: Option<String>,
    pub old_name: Option<String>,
    pub plugin: Option<String>,
    pub sample: Option<String>,
    pub volume: Option<f32>,
    pub pan: Option<f32>,
    pub insert: Option<i8>,
    pub color: Option<u32>,
    pub root_note: Option<u32>,
    pub children: Vec<u16>,
    /// The plugin's saved state.
    pub data: Option<Vec<u8>>,
    /// An automation clip's points (channel type 5).
    pub automation: Option<Vec<FlAutoPoint>>,
}

/// One point of an automation clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlAutoPoint {
    /// Beats from the clip's start.
    pub beats: f64,
    /// 0.0 to 1.0 over the target's range.
    pub value: f64,
    pub tension: f32,
    pub mode: u8,
}

/// A pattern control point: one value of a channel setting at a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlControl {
    pub position: u32,
    pub channel: u16,
    pub param: u16,
    /// In the setting's own unit, such as 0 to 12800 for volume.
    pub value: i32,
}

/// A link from an automation clip channel to what it drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlLink {
    /// The automation channel's number.
    pub clip: u16,
    /// FL's target word: a channel, mixer or plugin setting.
    pub target: u32,
}

/// One note in a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlNote {
    pub position: u32,
    pub flags: u16,
    pub channel: u16,
    pub length: u32,
    pub key: u16,
    /// Shared by the notes of one group; 0 when ungrouped.
    pub group: u16,
    pub fine_pitch: u8,
    pub release: u8,
    pub color: u8,
    pub pan: u8,
    pub velocity: u8,
    pub mod_x: u8,
    pub mod_y: u8,
}

/// A pattern as FL saved it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FlPattern {
    pub name: Option<String>,
    pub color: Option<u32>,
    pub notes: Vec<FlNote>,
    /// Step-sequencer steps: channel and step number.
    pub steps: Vec<(u16, u16)>,
    pub controls: Vec<FlControl>,
}

/// One playlist item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlItem {
    pub position: u32,
    pub pattern_base: u16,
    pub item_index: u16,
    pub length: u32,
    pub track_rvidx: u16,
    pub flags: u16,
    /// The clip's start inside its source, as stored: pattern ticks as an
    /// integer, audio milliseconds or automation beats as a float.
    pub start_offset: u32,
}

/// One effect slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FlSlot {
    pub index: Option<u16>,
    pub internal: Option<String>,
    pub name: Option<String>,
    pub wrapper_slot: Option<u16>,
    /// The plugin's saved state.
    pub data: Option<Vec<u8>>,
}

/// One mixer insert. Index 0 is master.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FlInsert {
    pub name: Option<String>,
    pub color: Option<u32>,
    pub routes: Vec<bool>,
    pub slots: Vec<FlSlot>,
}

/// A mixer value from the shared parameter list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlParam {
    pub id: u8,
    pub insert: u16,
    pub slot: u16,
    pub value: i32,
}

/// Everything read from a file, keyed by FL's own numbers.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FlProject {
    pub version: FlVersion,
    pub ppq: u16,
    pub tempo: Option<f64>,
    pub tempo_coarse: Option<u32>,
    pub tempo_fine: Option<u32>,
    pub numerator: Option<u8>,
    pub beat: Option<u8>,
    pub title: Option<String>,
    pub comments: Option<String>,
    pub genre: Option<String>,
    pub artists: Option<String>,
    pub created_days: Option<f64>,
    pub channels: Vec<FlChannel>,
    pub patterns: BTreeMap<u16, FlPattern>,
    pub items: Vec<FlItem>,
    pub track_names: BTreeMap<u16, String>,
    pub inserts: Vec<FlInsert>,
    pub params: Vec<FlParam>,
    pub links: Vec<FlLink>,
    pub arrangements: u32,
    /// Names of every arrangement, in file order; `None` when unnamed.
    pub arrangement_names: Vec<Option<String>>,
    /// Problems found while reading, in file order.
    pub warnings: Vec<String>,
}

/// Where a sample path from the file was looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SampleLookup {
    /// The file to use, found or not.
    pub path: PathBuf,
    /// Whether the file exists.
    pub found: bool,
}
