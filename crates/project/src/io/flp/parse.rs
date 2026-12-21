//! Turning raw events into channels, patterns, playlist items and inserts.
//!
//! FL writes a project as one flat event list. "New channel" and "new
//! pattern" events set what the following events describe, and each mixer
//! insert ends with its output event.

use super::config::*;
use super::types::{
    Event, FlAutoPoint, FlChannel, FlControl, FlInsert, FlItem, FlLink, FlNote, FlParam, FlPattern,
    FlProject, FlSlot, FlVersion, RawFile,
};

/// What plugin events belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Nothing,
    Channel,
    Insert,
}

struct Parser {
    project: FlProject,
    owner: Owner,
    pattern: Option<u16>,
    track: Option<u16>,
    slot: Option<FlSlot>,
    insert: FlInsert,
    unicode: bool,
}

/// Reads every event into a project still in FL's own terms.
pub(crate) fn parse(raw: &RawFile<'_>) -> FlProject {
    let version = raw
        .events
        .iter()
        .find_map(|event| match event {
            Event::Data(FL_VERSION, bytes) => Some(parse_version(bytes)),
            _ => None,
        })
        .unwrap_or_default();
    let mut parser = Parser {
        project: FlProject {
            version,
            ppq: raw.ppq,
            ..FlProject::default()
        },
        owner: Owner::Nothing,
        pattern: None,
        track: None,
        slot: None,
        insert: FlInsert::default(),
        unicode: version >= FlVersion(UNICODE_VERSION.0, UNICODE_VERSION.1, 0),
    };
    for event in &raw.events {
        match *event {
            Event::Value(id, value) => parser.value(id, value),
            Event::Data(id, bytes) => parser.data(id, bytes),
        }
    }
    parser.finish_slot();
    if raw.truncated {
        parser
            .project
            .warnings
            .push("The file is cut short; only the part before the cut was imported.".to_owned());
    }
    parser.project
}

/// "20.8.4.2576" as numbers; parts that are not numbers read as zero.
fn parse_version(bytes: &[u8]) -> FlVersion {
    let text = latin1(bytes);
    let mut parts = text
        .split('.')
        .map(|part| part.trim().parse::<u32>().unwrap_or(0));
    FlVersion(
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Bytes as Latin-1, up to the first NUL.
fn latin1(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| char::from(*byte))
        .collect()
}

/// UTF-16LE up to the first NUL. An odd last byte is dropped.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at.checked_add(2)?)?
        .try_into()
        .ok()
        .map(u16::from_le_bytes)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at.checked_add(4)?)?
        .try_into()
        .ok()
        .map(u32::from_le_bytes)
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    u32_at(bytes, at).map(|value| i32::from_le_bytes(value.to_le_bytes()))
}

fn f32_at(bytes: &[u8], at: usize) -> Option<f32> {
    u32_at(bytes, at).map(f32::from_bits)
}

fn f64_at(bytes: &[u8], at: usize) -> Option<f64> {
    bytes
        .get(at..at.checked_add(8)?)?
        .try_into()
        .ok()
        .map(f64::from_le_bytes)
}

fn byte_at(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

/// The low 16 bits; FL widens word events to 32 for us.
fn word(value: u32) -> u16 {
    u16::try_from(value & 0xffff).unwrap_or(0)
}

/// The low 8 bits.
fn low_byte(value: u32) -> u8 {
    u8::try_from(value & 0xff).unwrap_or(0)
}

impl Parser {
    fn text(&self, bytes: &[u8]) -> Option<String> {
        let text = if self.unicode {
            utf16(bytes)
        } else {
            latin1(bytes)
        };
        let text = text.trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    fn channel(&mut self) -> Option<&mut FlChannel> {
        match self.owner {
            Owner::Channel => self.project.channels.last_mut(),
            Owner::Nothing | Owner::Insert => None,
        }
    }

    fn pattern(&mut self) -> Option<&mut FlPattern> {
        let number = self.pattern?;
        Some(self.project.patterns.entry(number).or_default())
    }

    /// From the first insert event on, plugin events describe effect slots.
    fn enter_mixer(&mut self) {
        self.owner = Owner::Insert;
    }

    fn slot(&mut self) -> &mut FlSlot {
        self.slot.get_or_insert_with(FlSlot::default)
    }

    fn finish_slot(&mut self) {
        if let Some(slot) = self.slot.take()
            && (slot.internal.is_some() || slot.name.is_some())
        {
            self.insert.slots.push(slot);
        }
    }

    /// Whether events now belong to an arrangement after the first.
    fn later_arrangement(&self) -> bool {
        self.project.arrangements > 1
    }

    fn value(&mut self, id: u8, value: u32) {
        match id {
            CHANNEL_NEW => {
                self.owner = Owner::Channel;
                self.project.channels.push(FlChannel {
                    iid: word(value),
                    ..FlChannel::default()
                });
            }
            PATTERN_NEW => self.pattern = Some(word(value)),
            TEMPO => self.project.tempo = Some(f64::from(value) / 1000.0),
            TEMPO_COARSE => self.project.tempo_coarse = Some(value),
            TEMPO_FINE => self.project.tempo_fine = Some(value),
            TIME_SIGNATURE_NUMERATOR => self.project.numerator = Some(low_byte(value)),
            TIME_SIGNATURE_BEAT => self.project.beat = Some(low_byte(value)),
            ARRANGEMENT_NEW => {
                self.project.arrangements += 1;
                self.project.arrangement_names.push(None);
                // Tracks of later arrangements are not imported.
                if self.later_arrangement() {
                    self.track = None;
                }
            }
            CHANNEL_TYPE => {
                if let Some(channel) = self.channel() {
                    channel.kind = low_byte(value);
                }
            }
            CHANNEL_ENABLED => {
                if let Some(channel) = self.channel() {
                    channel.enabled = Some(value != 0);
                }
            }
            CHANNEL_ROUTED_TO => {
                if let Some(channel) = self.channel() {
                    channel.insert = Some(i8::from_le_bytes([low_byte(value)]));
                }
            }
            CHANNEL_VOLUME_WORD => {
                if let Some(channel) = self.channel() {
                    channel.volume.get_or_insert(f32::from(word(value)));
                }
            }
            CHANNEL_PAN_WORD => {
                if let Some(channel) = self.channel() {
                    channel.pan.get_or_insert(f32::from(word(value)));
                }
            }
            CHANNEL_ROOT_NOTE => {
                if let Some(channel) = self.channel() {
                    channel.root_note = Some(value);
                }
            }
            LAYER_CHILD => {
                if let Some(channel) = self.channel() {
                    channel.children.push(word(value));
                }
            }
            STEP_DOT => {
                let channel = match self.owner {
                    Owner::Channel => self.project.channels.last().map(|channel| channel.iid),
                    Owner::Nothing | Owner::Insert => None,
                };
                if let (Some(channel), Some(pattern)) = (channel, self.pattern()) {
                    pattern.steps.push((channel, word(value) & STEP_MASK));
                }
            }
            PLUGIN_COLOR => {
                if let Some(channel) = self.channel() {
                    channel.color = Some(value);
                }
            }
            PATTERN_COLOR => {
                if let Some(pattern) = self.pattern() {
                    pattern.color = Some(value);
                }
            }
            INSERT_COLOR => {
                self.enter_mixer();
                self.insert.color = Some(value);
            }
            SLOT_INDEX => {
                // The index event starts a slot (PyFLP reads it so).
                self.enter_mixer();
                self.finish_slot();
                self.slot().index = Some(word(value));
            }
            INSERT_INPUT => self.enter_mixer(),
            INSERT_OUTPUT => {
                self.enter_mixer();
                self.finish_slot();
                let insert = std::mem::take(&mut self.insert);
                self.project.inserts.push(insert);
            }
            _ => {}
        }
    }

    fn data(&mut self, id: u8, bytes: &[u8]) {
        match id {
            PROJECT_TITLE => self.project.title = self.text(bytes),
            PROJECT_COMMENTS => self.project.comments = self.text(bytes),
            PROJECT_GENRE => self.project.genre = self.text(bytes),
            PROJECT_ARTISTS => self.project.artists = self.text(bytes),
            PROJECT_TIMESTAMP => self.project.created_days = f64_at(bytes, 0),
            PATTERN_NAME => {
                let name = self.text(bytes);
                if let Some(pattern) = self.pattern() {
                    pattern.name = name;
                }
            }
            PATTERN_NOTES => {
                let notes = parse_notes(bytes);
                if let Some(pattern) = self.pattern() {
                    pattern.notes.extend(notes);
                }
            }
            PATTERN_CONTROLS => {
                let controls = parse_controls(bytes);
                if let Some(pattern) = self.pattern() {
                    pattern.controls.extend(controls);
                }
            }
            AUTOMATION_DATA => {
                let points = parse_automation(bytes);
                if let Some(channel) = self.channel() {
                    channel.automation = points;
                }
            }
            AUTOMATION_LINK => {
                if let Some(link) = parse_link(bytes) {
                    self.project.links.push(link);
                }
            }
            ARRANGEMENT_NAME => {
                let name = self.text(bytes);
                if let Some(last) = self.project.arrangement_names.last_mut() {
                    *last = name;
                }
            }
            PLUGIN_DATA => match self.owner {
                Owner::Insert => self.slot().data = Some(bytes.to_vec()),
                Owner::Channel => {
                    if let Some(channel) = self.channel() {
                        channel.data = Some(bytes.to_vec());
                    }
                }
                Owner::Nothing => {}
            },
            CHANNEL_NAME_OLD => {
                let name = self.text(bytes);
                if let Some(channel) = self.channel() {
                    channel.old_name = name;
                }
            }
            SAMPLE_PATH => {
                let path = self.text(bytes);
                if let Some(channel) = self.channel() {
                    channel.sample = path;
                }
            }
            CHANNEL_LEVELS => {
                if let Some(channel) = self.channel() {
                    if let Some(pan) = i32_at(bytes, 0) {
                        channel.pan = Some(pan as f32);
                    }
                    if let Some(volume) = u32_at(bytes, 4) {
                        channel.volume = Some(volume as f32);
                    }
                }
            }
            PLUGIN_INTERNAL_NAME => {
                let name = self.text(bytes);
                match self.owner {
                    Owner::Insert => {
                        // FL 9 writes no slot index event: a new internal
                        // name starts the next slot.
                        if self
                            .slot
                            .as_ref()
                            .is_some_and(|slot| slot.internal.is_some())
                        {
                            self.finish_slot();
                        }
                        self.slot().internal = name;
                    }
                    Owner::Channel => {
                        if let Some(channel) = self.channel() {
                            channel.plugin = name;
                        }
                    }
                    Owner::Nothing => {}
                }
            }
            PLUGIN_NAME => {
                let name = self.text(bytes);
                match self.owner {
                    Owner::Insert => self.slot().name = name,
                    Owner::Channel => {
                        if let Some(channel) = self.channel() {
                            channel.name = name;
                        }
                    }
                    Owner::Nothing => {}
                }
            }
            PLUGIN_WRAPPER => {
                if self.owner == Owner::Insert {
                    let index = u32_at(bytes, WRAPPER_SLOT_OFFSET)
                        .and_then(|index| u16::try_from(index).ok());
                    self.slot().wrapper_slot = index;
                }
            }
            PLAYLIST_ITEMS => {
                // Later arrangements are not imported; the first is the song.
                if !self.later_arrangement() && self.project.items.is_empty() {
                    self.project.items = parse_items(bytes);
                }
            }
            TRACK_DATA => {
                if !self.later_arrangement() {
                    self.track = Some(self.track.map_or(0, |track| track.saturating_add(1)));
                }
            }
            TRACK_NAME => {
                if let (Some(track), Some(name)) = (self.track, self.text(bytes)) {
                    self.project.track_names.insert(track, name);
                }
            }
            INSERT_NAME => {
                self.enter_mixer();
                self.insert.name = self.text(bytes);
            }
            INSERT_FLAGS => self.enter_mixer(),
            INSERT_ROUTING => {
                self.enter_mixer();
                self.insert.routes = bytes.iter().map(|byte| *byte != 0).collect();
            }
            MIXER_PARAMS => self.project.params = parse_params(bytes),
            _ => {}
        }
    }
}

fn parse_notes(bytes: &[u8]) -> Vec<FlNote> {
    bytes
        .as_chunks::<NOTE_SIZE>()
        .0
        .iter()
        .map(|note| FlNote {
            position: u32_at(note, 0).unwrap_or(0),
            flags: u16_at(note, 4).unwrap_or(0),
            channel: u16_at(note, 6).unwrap_or(0),
            length: u32_at(note, 8).unwrap_or(0),
            key: u16_at(note, 12).unwrap_or(0),
            group: u16_at(note, 14).unwrap_or(0),
            fine_pitch: byte_at(note, 16),
            release: byte_at(note, 18),
            color: byte_at(note, 19),
            pan: byte_at(note, 20),
            velocity: byte_at(note, 21),
            mod_x: byte_at(note, 22),
            mod_y: byte_at(note, 23),
        })
        .collect()
}

fn parse_items(bytes: &[u8]) -> Vec<FlItem> {
    let size = if bytes.len().is_multiple_of(PLAYLIST_ITEM_SIZE_WIDE)
        && !bytes.len().is_multiple_of(PLAYLIST_ITEM_SIZE)
    {
        PLAYLIST_ITEM_SIZE_WIDE
    } else {
        PLAYLIST_ITEM_SIZE
    };
    bytes
        .chunks_exact(size)
        .map(|item| FlItem {
            position: u32_at(item, 0).unwrap_or(0),
            pattern_base: u16_at(item, 4).unwrap_or(0),
            item_index: u16_at(item, 6).unwrap_or(0),
            length: u32_at(item, 8).unwrap_or(0),
            track_rvidx: u16_at(item, 12).unwrap_or(0),
            flags: u16_at(item, 18).unwrap_or(0),
            start_offset: u32_at(item, 24).unwrap_or(u32::MAX),
        })
        .collect()
}

fn parse_controls(bytes: &[u8]) -> Vec<FlControl> {
    bytes
        .as_chunks::<CONTROL_SIZE>()
        .0
        .iter()
        .map(|record| FlControl {
            position: u32_at(record, 0).unwrap_or(0),
            param: u16_at(record, 4).unwrap_or(0),
            channel: u16_at(record, 6).unwrap_or(0),
            value: i32_at(record, 8).unwrap_or(0),
        })
        .collect()
}

/// An automation clip's points, with positions made absolute. `None` when
/// the data is shorter than its header says.
fn parse_automation(bytes: &[u8]) -> Option<Vec<FlAutoPoint>> {
    let count = usize::try_from(u32_at(bytes, AUTOMATION_COUNT_OFFSET)?).ok()?;
    let end = AUTOMATION_HEADER_SIZE.checked_add(count.checked_mul(AUTOMATION_POINT_SIZE)?)?;
    let body = bytes.get(AUTOMATION_HEADER_SIZE..end)?;
    let mut beats = 0.0;
    let points = body
        .as_chunks::<AUTOMATION_POINT_SIZE>()
        .0
        .iter()
        .map(|point| {
            beats += f64_at(point, 0)
                .filter(|delta| delta.is_finite())
                .unwrap_or(0.0);
            FlAutoPoint {
                beats,
                value: f64_at(point, AUTOMATION_POINT_VALUE_OFFSET)
                    .filter(|value| value.is_finite())
                    .unwrap_or(0.0),
                tension: f32_at(point, AUTOMATION_POINT_TENSION_OFFSET)
                    .filter(|tension| tension.is_finite())
                    .unwrap_or(0.0),
                mode: byte_at(point, AUTOMATION_POINT_MODE_OFFSET),
            }
        })
        .collect();
    Some(points)
}

/// An automation link. Controller links, which start with a nonzero word,
/// are not automation clips.
fn parse_link(bytes: &[u8]) -> Option<FlLink> {
    if bytes.len() < LINK_MIN_SIZE || u16_at(bytes, 0)? != 0 {
        return None;
    }
    Some(FlLink {
        clip: u16_at(bytes, LINK_CLIP_OFFSET)?,
        target: u32_at(bytes, LINK_TARGET_OFFSET)?,
    })
}

/// The insert and slot of a mixer place word.
pub(crate) fn mixer_place(place: u16) -> (u16, u16) {
    let base = if place >= MIXER_PLACE_BASE {
        MIXER_PLACE_BASE
    } else if place >= MIXER_PLACE_BASE_OLD {
        MIXER_PLACE_BASE_OLD
    } else {
        0
    };
    let offset = place - base;
    (offset / MIXER_PLACE_STRIDE, offset % MIXER_PLACE_STRIDE)
}

fn parse_params(bytes: &[u8]) -> Vec<FlParam> {
    bytes
        .as_chunks::<MIXER_PARAM_SIZE>()
        .0
        .iter()
        .map(|param| {
            let (insert, slot) = mixer_place(u16_at(param, 6).unwrap_or(0));
            FlParam {
                id: byte_at(param, 4),
                insert,
                slot,
                value: i32_at(param, 8).unwrap_or(0),
            }
        })
        .collect()
}
