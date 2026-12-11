//! Standard MIDI File writer.

use super::config::*;
use super::types::{MidiEvent, MidiFile, MidiFormat, TimedEvent};

fn push_vlq(out: &mut Vec<u8>, value: u32) {
    let value = value.min(VLQ_MAX);
    let mut groups = [0u8; VLQ_MAX_BYTES];
    let mut count = 0;
    let mut rest = value;
    loop {
        groups[count] = (rest & u32::from(VLQ_MASK)) as u8;
        count += 1;
        rest >>= VLQ_BITS;
        if rest == 0 {
            break;
        }
    }
    for index in (0..count).rev() {
        let more = if index > 0 { VLQ_MORE } else { 0 };
        out.push(groups[index] | more);
    }
}

fn push_meta(out: &mut Vec<u8>, kind: u8, data: &[u8]) {
    out.extend([META, kind]);
    push_vlq(out, u32::try_from(data.len()).unwrap_or(VLQ_MAX));
    out.extend_from_slice(data);
}

fn push_event(out: &mut Vec<u8>, event: &MidiEvent) {
    match event {
        MidiEvent::NoteOn {
            channel,
            key,
            velocity,
        } => out.extend([
            NOTE_ON | (channel & CHANNEL_MASK),
            key & DATA_MAX,
            velocity & DATA_MAX,
        ]),
        MidiEvent::NoteOff { channel, key } => {
            out.extend([NOTE_OFF | (channel & CHANNEL_MASK), key & DATA_MAX, 0]);
        }
        MidiEvent::Tempo(micros) => {
            let bytes = micros.to_be_bytes();
            push_meta(out, META_TEMPO, &bytes[1..]);
        }
        MidiEvent::TimeSignature {
            numerator,
            denominator_power,
        } => push_meta(
            out,
            META_TIME_SIGNATURE,
            &[
                *numerator,
                *denominator_power,
                CLOCKS_PER_CLICK,
                THIRTY_SECONDS_PER_QUARTER,
            ],
        ),
        MidiEvent::TrackName(name) => push_meta(out, META_TRACK_NAME, name.as_bytes()),
        MidiEvent::Other => {}
    }
}

fn track_body(events: &[TimedEvent]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut last = 0u64;
    for timed in events {
        if timed.event == MidiEvent::Other {
            continue;
        }
        let delta = timed.tick.saturating_sub(last);
        last = last.max(timed.tick);
        push_vlq(&mut out, u32::try_from(delta).unwrap_or(VLQ_MAX));
        push_event(&mut out, &timed.event);
    }
    push_vlq(&mut out, 0);
    push_meta(&mut out, META_END_OF_TRACK, &[]);
    out
}

/// Encodes a MIDI file. Events must be sorted by tick within each track;
/// `Other` events are skipped and every track gets an end-of-track event.
pub fn write_midi(file: &MidiFile) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(HEADER_ID);
    out.extend(HEADER_LENGTH.to_be_bytes());
    let format: u16 = match file.format {
        MidiFormat::Single => 0,
        MidiFormat::Multi => 1,
    };
    out.extend(format.to_be_bytes());
    out.extend(
        u16::try_from(file.tracks.len())
            .unwrap_or(u16::MAX)
            .to_be_bytes(),
    );
    out.extend((file.ppq & !SMPTE_FLAG).to_be_bytes());
    for events in &file.tracks {
        let body = track_body(events);
        out.extend_from_slice(TRACK_ID);
        out.extend(u32::try_from(body.len()).unwrap_or(u32::MAX).to_be_bytes());
        out.extend(body);
    }
    out
}
