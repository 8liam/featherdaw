//! Conversion between raw MIDI files and songs in project ticks.

use std::collections::{BTreeMap, HashMap, VecDeque};

use studio_core::{Bpm, PPQ, Tick, TimeSignature};

use super::config::*;
use super::types::{MidiEvent, MidiFile, MidiFormat, MidiNote, MidiPart, MidiSong, TimedEvent};

/// Rescales a tick in `ppq` to project ticks, rounding to the nearest.
pub fn to_project_ticks(tick: u64, ppq: u16) -> Tick {
    let ppq = u128::from(ppq.max(1));
    let scaled = (u128::from(tick) * u128::from(PPQ) + ppq / 2) / ppq;
    Tick(u64::try_from(scaled).unwrap_or(u64::MAX))
}

/// BPM of a tempo event.
pub fn bpm_from_micros(micros: u32) -> Bpm {
    Bpm(MICROS_PER_MINUTE / f64::from(micros.max(1)))
}

/// Tempo event value of a BPM.
pub fn micros_from_bpm(bpm: Bpm) -> u32 {
    (MICROS_PER_MINUTE / bpm.clamped().0).round() as u32
}

fn velocity_byte(velocity: f32) -> u8 {
    ((velocity.clamp(0.0, 1.0) * f32::from(DATA_MAX)).round() as u8).clamp(1, DATA_MAX)
}

fn time_signature(numerator: u8, power: u8) -> Option<TimeSignature> {
    let denominator = 1u8.checked_shl(u32::from(power))?;
    let signature = TimeSignature {
        numerator,
        denominator,
    };
    signature.is_valid().then_some(signature)
}

/// Where a part's notes come from: track index and MIDI channel.
type PartKey = (usize, u8);

#[derive(Default)]
struct PartBuilder {
    notes: Vec<MidiNote>,
    open: HashMap<u8, VecDeque<(u64, u8)>>,
}

impl PartBuilder {
    fn close(&mut self, key: u8, start: u64, velocity: u8, end: u64, ppq: u16) {
        let start_tick = to_project_ticks(start, ppq);
        let end_tick = to_project_ticks(end, ppq);
        self.notes.push(MidiNote {
            start: start_tick,
            length: Tick(end_tick.0.saturating_sub(start_tick.0).max(1)),
            key,
            velocity: f32::from(velocity) / f32::from(DATA_MAX),
        });
    }
}

/// The song in a MIDI file. Type 1 files give one part per track and
/// channel, type 0 files one part per channel. Overlapping notes of the
/// same key end first-in first-out; notes still held at the end of a track
/// end with its last event.
pub fn song_from_file(file: &MidiFile) -> MidiSong {
    let mut tempos: BTreeMap<u64, Bpm> = BTreeMap::new();
    let mut signature: Option<(u64, TimeSignature)> = None;
    let mut names: HashMap<usize, String> = HashMap::new();
    let mut parts: BTreeMap<PartKey, PartBuilder> = BTreeMap::new();
    for (track, events) in file.tracks.iter().enumerate() {
        let last = events.last().map_or(0, |event| event.tick);
        for TimedEvent { tick, event } in events {
            match event {
                MidiEvent::NoteOn {
                    channel,
                    key,
                    velocity,
                } => parts
                    .entry((track, *channel))
                    .or_default()
                    .open
                    .entry(*key)
                    .or_default()
                    .push_back((*tick, *velocity)),
                MidiEvent::NoteOff { channel, key } => {
                    if let Some(part) = parts.get_mut(&(track, *channel))
                        && let Some((start, velocity)) =
                            part.open.get_mut(key).and_then(VecDeque::pop_front)
                    {
                        part.close(*key, start, velocity, *tick, file.ppq);
                    }
                }
                MidiEvent::Tempo(micros) => {
                    tempos.insert(*tick, bpm_from_micros(*micros));
                }
                MidiEvent::TimeSignature {
                    numerator,
                    denominator_power,
                } => {
                    if signature.is_none_or(|(at, _)| *tick < at)
                        && let Some(found) = time_signature(*numerator, *denominator_power)
                    {
                        signature = Some((*tick, found));
                    }
                }
                MidiEvent::TrackName(name) if !name.is_empty() => {
                    names.entry(track).or_insert_with(|| name.clone());
                }
                MidiEvent::TrackName(_) | MidiEvent::Other => {}
            }
        }
        for ((part_track, _), part) in parts.iter_mut() {
            if *part_track != track {
                continue;
            }
            let held: Vec<_> = part
                .open
                .drain()
                .flat_map(|(key, starts)| starts.into_iter().map(move |(s, v)| (key, s, v)))
                .collect();
            for (key, start, velocity) in held {
                part.close(key, start, velocity, last, file.ppq);
            }
        }
    }
    let mut channels_per_track: HashMap<usize, usize> = HashMap::new();
    for (track, _) in parts.keys() {
        *channels_per_track.entry(*track).or_default() += 1;
    }
    let parts = parts
        .into_iter()
        .filter(|(_, part)| !part.notes.is_empty())
        .map(|((track, channel), mut part)| {
            part.notes.sort_by_key(|note| (note.start, note.key));
            let shared = channels_per_track.get(&track).copied().unwrap_or(1) > 1
                || file.format == MidiFormat::Single;
            let name = match names.get(&track) {
                Some(name) if shared => format!("{name} {}", channel + 1),
                Some(name) => name.clone(),
                None => format!("{UNNAMED_PART} {}", channel + 1),
            };
            MidiPart {
                name,
                channel,
                notes: part.notes,
            }
        })
        .collect();
    MidiSong {
        tempos: tempos
            .into_iter()
            .map(|(tick, bpm)| (to_project_ticks(tick, file.ppq), bpm))
            .collect(),
        time_signature: signature.map(|(_, signature)| signature),
        parts,
    }
}

/// A type 1 file at `EXPORT_PPQ`: a tempo track with the time signature
/// and tempo changes, then one track per part.
pub fn file_from_song(song: &MidiSong) -> MidiFile {
    let mut tempo_track = vec![TimedEvent {
        tick: 0,
        event: MidiEvent::TrackName(TEMPO_TRACK_NAME.to_owned()),
    }];
    if let Some(signature) = song.time_signature {
        tempo_track.push(TimedEvent {
            tick: 0,
            event: MidiEvent::TimeSignature {
                numerator: signature.numerator,
                denominator_power: signature.denominator.trailing_zeros() as u8,
            },
        });
    }
    let tempos = if song.tempos.is_empty() {
        vec![(Tick::ZERO, song.tempo())]
    } else {
        song.tempos.clone()
    };
    tempo_track.extend(tempos.into_iter().map(|(tick, bpm)| TimedEvent {
        tick: tick.0,
        event: MidiEvent::Tempo(micros_from_bpm(bpm)),
    }));
    let mut tracks = vec![tempo_track];
    for part in &song.parts {
        let channel = part.channel % CHANNELS;
        // Offs sort before ons at the same tick, so repeated keys retrigger.
        let mut notes: Vec<(u64, bool, MidiEvent)> = Vec::with_capacity(part.notes.len() * 2);
        for note in &part.notes {
            notes.push((
                note.start.0,
                true,
                MidiEvent::NoteOn {
                    channel,
                    key: note.key.min(DATA_MAX),
                    velocity: velocity_byte(note.velocity),
                },
            ));
            notes.push((
                note.start.0.saturating_add(note.length.0.max(1)),
                false,
                MidiEvent::NoteOff {
                    channel,
                    key: note.key.min(DATA_MAX),
                },
            ));
        }
        notes.sort_by_key(|(tick, on, _)| (*tick, *on));
        let mut track = vec![TimedEvent {
            tick: 0,
            event: MidiEvent::TrackName(part.name.clone()),
        }];
        track.extend(
            notes
                .into_iter()
                .map(|(tick, _, event)| TimedEvent { tick, event }),
        );
        tracks.push(track);
    }
    MidiFile {
        format: MidiFormat::Multi,
        ppq: EXPORT_PPQ,
        tracks,
    }
}
