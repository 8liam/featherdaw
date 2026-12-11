//! Standard MIDI File reader.

use super::config::*;
use super::types::{MidiError, MidiEvent, MidiFile, MidiFormat, TimedEvent};

/// A cursor over bytes that fails with `Truncated` past the end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn done(&self) -> bool {
        self.at >= self.bytes.len()
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], MidiError> {
        let end = self.at.checked_add(count).ok_or(MidiError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(MidiError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, MidiError> {
        Ok(self.take(1)?[0])
    }

    fn peek(&self) -> Result<u8, MidiError> {
        self.bytes.get(self.at).copied().ok_or(MidiError::Truncated)
    }

    fn u16(&mut self) -> Result<u16, MidiError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, MidiError> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn vlq(&mut self) -> Result<u32, MidiError> {
        let mut value = 0u32;
        for _ in 0..VLQ_MAX_BYTES {
            let byte = self.byte()?;
            value = (value << VLQ_BITS) | u32::from(byte & VLQ_MASK);
            if byte & VLQ_MORE == 0 {
                return Ok(value);
            }
        }
        Err(MidiError::BadLength)
    }

    fn sized(&mut self) -> Result<&'a [u8], MidiError> {
        let length = self.vlq()?;
        self.take(length as usize)
    }
}

/// Parses a format 0 or 1 Standard MIDI File.
pub fn parse_midi(bytes: &[u8]) -> Result<MidiFile, MidiError> {
    let mut reader = Reader::new(bytes);
    if reader
        .take(HEADER_ID.len())
        .map_err(|_| MidiError::NotMidi)?
        != HEADER_ID
    {
        return Err(MidiError::NotMidi);
    }
    let header_length = reader.u32()?;
    if header_length < HEADER_LENGTH {
        return Err(MidiError::NotMidi);
    }
    let format = match reader.u16()? {
        0 => MidiFormat::Single,
        1 => MidiFormat::Multi,
        other => return Err(MidiError::UnsupportedFormat(other)),
    };
    let track_count = reader.u16()?;
    let division = reader.u16()?;
    if division & SMPTE_FLAG != 0 {
        return Err(MidiError::Smpte);
    }
    reader.take((header_length - HEADER_LENGTH) as usize)?;
    let mut tracks = Vec::with_capacity(usize::from(track_count));
    while tracks.len() < usize::from(track_count) && !reader.done() {
        let id = reader.take(TRACK_ID.len())?;
        let length = reader.u32()? as usize;
        let body = reader.take(length)?;
        if id == TRACK_ID {
            tracks.push(parse_track(body)?);
        }
    }
    Ok(MidiFile {
        format,
        ppq: division.max(1),
        tracks,
    })
}

fn parse_track(body: &[u8]) -> Result<Vec<TimedEvent>, MidiError> {
    let mut reader = Reader::new(body);
    let mut events = Vec::new();
    let mut tick = 0u64;
    let mut running: Option<u8> = None;
    while !reader.done() {
        tick += u64::from(reader.vlq()?);
        let first = reader.peek()?;
        let status = if first >= STATUS_BIT {
            reader.byte()?
        } else {
            running.ok_or(MidiError::NoStatus)?
        };
        let event = match status {
            META => {
                let kind = reader.byte()?;
                let data = reader.sized()?;
                running = None;
                let event = meta(kind, data);
                if kind == META_END_OF_TRACK {
                    events.push(TimedEvent { tick, event });
                    break;
                }
                event
            }
            SYSEX | SYSEX_ESCAPE => {
                reader.sized()?;
                running = None;
                MidiEvent::Other
            }
            _ if status >= SYSEX => MidiEvent::Other,
            _ => {
                running = Some(status);
                channel_event(status, &mut reader)?
            }
        };
        events.push(TimedEvent { tick, event });
    }
    Ok(events)
}

fn meta(kind: u8, data: &[u8]) -> MidiEvent {
    match kind {
        META_TEMPO if data.len() >= TEMPO_LENGTH => {
            MidiEvent::Tempo(u32::from_be_bytes([0, data[0], data[1], data[2]]))
        }
        META_TIME_SIGNATURE if data.len() >= TIME_SIGNATURE_LENGTH => MidiEvent::TimeSignature {
            numerator: data[0],
            denominator_power: data[1],
        },
        META_TRACK_NAME => MidiEvent::TrackName(String::from_utf8_lossy(data).trim().to_owned()),
        _ => MidiEvent::Other,
    }
}

fn channel_event(status: u8, reader: &mut Reader<'_>) -> Result<MidiEvent, MidiError> {
    let channel = status & CHANNEL_MASK;
    let kind = status & STATUS_MASK;
    let first = reader.byte()? & DATA_MAX;
    if matches!(kind, PROGRAM_CHANGE | CHANNEL_PRESSURE) {
        return Ok(MidiEvent::Other);
    }
    let second = reader.byte()? & DATA_MAX;
    Ok(match kind {
        NOTE_ON if second > 0 => MidiEvent::NoteOn {
            channel,
            key: first,
            velocity: second,
        },
        NOTE_ON | NOTE_OFF => MidiEvent::NoteOff {
            channel,
            key: first,
        },
        // Aftertouch, controllers and pitch bend carry no notes.
        _ => MidiEvent::Other,
    })
}
