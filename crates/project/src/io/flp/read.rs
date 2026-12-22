//! Splitting a file into header and events. Never panics: a file cut short
//! keeps the events read so far and is marked truncated.

use super::config::{DATA_ID, DWORD, HEADER_ID, HEADER_MIN_LENGTH, TEXT, VARINT_MAX_BYTES, WORD};
use super::types::{Event, FlpError, RawFile};

/// A cursor over bytes that reports running out instead of panicking.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).and_then(|bytes| bytes.first().copied())
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2)?.try_into().ok().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    /// FL's variable-length size: seven bits per byte, low bits first.
    fn varint(&mut self) -> Option<usize> {
        let mut value: u64 = 0;
        for group in 0..VARINT_MAX_BYTES {
            let byte = self.u8()?;
            value |= u64::from(byte & 0x7f) << (7 * group);
            if byte & 0x80 == 0 {
                return usize::try_from(value).ok();
            }
        }
        None
    }

    fn is_empty(&self) -> bool {
        self.at >= self.bytes.len()
    }
}

/// Reads the header and every event of an FL Studio project.
pub(crate) fn read_events(bytes: &[u8]) -> Result<RawFile<'_>, FlpError> {
    let mut reader = Reader::new(bytes);
    if reader.take(HEADER_ID.len()) != Some(HEADER_ID.as_slice()) {
        return Err(FlpError::NotFlp);
    }
    let header_length = reader
        .u32()
        .and_then(|length| usize::try_from(length).ok())
        .filter(|length| *length >= HEADER_MIN_LENGTH)
        .ok_or(FlpError::TruncatedHeader)?;
    let header = reader
        .take(header_length)
        .ok_or(FlpError::TruncatedHeader)?;
    let ppq = header
        .get(4..6)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u16::from_le_bytes)
        .ok_or(FlpError::TruncatedHeader)?;
    // Some writers put other chunks first; skip to the event data.
    let (data, declared_short) = loop {
        let id = reader.take(DATA_ID.len()).ok_or(FlpError::NoData)?;
        let length = reader
            .u32()
            .and_then(|length| usize::try_from(length).ok())
            .ok_or(FlpError::NoData)?;
        if id == DATA_ID.as_slice() {
            let start = reader.at;
            let end = start.saturating_add(length);
            let short = end > bytes.len();
            let data = bytes
                .get(start..end.min(bytes.len()))
                .ok_or(FlpError::NoData)?;
            break (data, short);
        }
        if reader.take(length).is_none() {
            return Err(FlpError::NoData);
        }
    };
    let (events, cut) = read_data(data);
    Ok(RawFile {
        ppq,
        events,
        truncated: cut || declared_short,
    })
}

/// Events in `data`, and whether the last one was cut short.
fn read_data(data: &[u8]) -> (Vec<Event<'_>>, bool) {
    let mut reader = Reader::new(data);
    let mut events = Vec::new();
    while !reader.is_empty() {
        let Some(id) = reader.u8() else {
            return (events, true);
        };
        let event = if id < WORD {
            reader.u8().map(|value| Event::Value(id, u32::from(value)))
        } else if id < DWORD {
            reader.u16().map(|value| Event::Value(id, u32::from(value)))
        } else if id < TEXT {
            reader.u32().map(|value| Event::Value(id, value))
        } else {
            reader
                .varint()
                .and_then(|length| reader.take(length))
                .map(|payload| Event::Data(id, payload))
        };
        match event {
            Some(event) => events.push(event),
            None => return (events, true),
        }
    }
    (events, false)
}
