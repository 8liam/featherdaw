//! The memory a sandboxed plugin and the app share: a ring of blocks with
//! their events and audio.
//!
//! The app is the only writer of `request` and the helper the only writer of
//! `reply`. Block `n` lives in place `n % RING_BLOCKS`. The app owns a place
//! from `reply == n` until it stores `request = n + RING_BLOCKS`; the helper
//! owns it in between. Release stores and acquire loads hand it over, so
//! neither side ever locks.

use std::io;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};
use std::time::Instant;

use studio_plugin::config::CHANNELS;
use studio_plugin::{
    Event, EventKind, ExpressionKind, NoteEvent, NoteExpressionEvent, NoteGlide, ParamId,
    ProcessBlock, TransportInfo,
};

use super::config::{LOOK_INTERVAL, RING_BLOCKS, RING_EVENTS, SPIN_TIME, SPINS};
use super::sys::{self, Mapping};

/// Audio buffers in a block: input, sidechain and output channels.
const BUFFERS: usize = 3 * CHANNELS;
const INPUTS: usize = 0;
const SIDECHAIN: usize = CHANNELS;
const OUTPUTS: usize = 2 * CHANNELS;

const FLAG_PLAYING: u32 = 1;
const FLAG_SIDECHAIN: u32 = 1 << 1;
const FLAG_RESET: u32 = 1 << 2;

const NOTE_ON: u32 = 1;
const NOTE_OFF: u32 = 2;
const ALL_NOTES_OFF: u32 = 3;
const PITCH_BEND: u32 = 4;
const PARAM: u32 = 5;
/// Note expressions, one kind each.
const NOTE_BEND: u32 = 6;
const NOTE_PRESSURE: u32 = 7;
const NOTE_TIMBRE: u32 = 8;

/// A block counter one side raises and the other waits for, alone on its cache
/// line, so the two sides do not slow each other.
#[repr(C, align(128))]
struct Counter {
    number: AtomicU64,
    /// Changes with every `number`; the waiting side sleeps on it.
    signal: AtomicU32,
    /// Whether the waiting side sleeps, so raising costs no system call
    /// otherwise.
    sleeping: AtomicU32,
}

impl Counter {
    fn raise(&self, number: u64) {
        self.number.store(number, Ordering::Release);
        // Sequentially consistent with the waiter: either it sees the new
        // signal, or this sees that it sleeps.
        self.signal.fetch_add(1, Ordering::SeqCst);
        if self.sleeping.load(Ordering::SeqCst) != 0 {
            sys::wake(&self.signal);
        }
    }

    /// Waits until the counter reaches `number` or `deadline` passes, or
    /// `gone` returns true. Returns whether it got there. Spins first, then
    /// sleeps without a lock.
    fn wait(&self, number: u64, deadline: Instant, gone: impl Fn() -> bool) -> bool {
        let reached = || self.number.load(Ordering::Acquire) >= number;
        let spin_until = deadline.min(Instant::now() + SPIN_TIME);
        loop {
            for _ in 0..SPINS {
                if reached() {
                    return true;
                }
                std::hint::spin_loop();
            }
            if Instant::now() >= spin_until {
                break;
            }
        }
        loop {
            let signal = self.signal.load(Ordering::SeqCst);
            self.sleeping.store(1, Ordering::SeqCst);
            fence(Ordering::SeqCst);
            let left = deadline.saturating_duration_since(Instant::now());
            let done = reached();
            if !done && !left.is_zero() && !gone() {
                sys::wait(&self.signal, signal, left.min(LOOK_INTERVAL));
                self.sleeping.store(0, Ordering::SeqCst);
                continue;
            }
            self.sleeping.store(0, Ordering::SeqCst);
            return done;
        }
    }
}

#[repr(C)]
struct Header {
    request: Counter,
    reply: Counter,
    /// Latency the plugin reported after its last block.
    latency: AtomicU32,
}

/// One event as plain numbers. Any bit pattern is valid, so a broken peer
/// cannot cause undefined behavior.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct WireEvent {
    offset: u32,
    kind: u32,
    /// Key or parameter id.
    id: u32,
    channel: u32,
    note_id: u32,
    has_note_id: u32,
    /// Velocity, bend or parameter value.
    value: f64,
    fine_pitch: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BlockHead {
    frames: u32,
    flags: u32,
    events: u32,
    beats_per_bar: u32,
    tempo: f64,
    position_beats: f64,
}

#[repr(C)]
struct BlockEvents {
    head: BlockHead,
    events: [WireEvent; RING_EVENTS],
}

impl WireEvent {
    /// The event in shared form. Glides are left out: hosted plugins ignore
    /// them.
    pub(super) fn encode(event: &Event) -> Self {
        let note = |kind, note: &NoteEvent| Self {
            offset: event.offset,
            kind,
            id: u32::from(note.key),
            channel: u32::from(note.channel),
            note_id: note.note_id.unwrap_or_default(),
            has_note_id: u32::from(note.note_id.is_some()),
            value: f64::from(note.velocity),
            fine_pitch: f64::from(note.fine_pitch),
        };
        let base = Self {
            offset: event.offset,
            ..Self::default()
        };
        match &event.kind {
            EventKind::NoteOn(on) => note(NOTE_ON, on),
            EventKind::NoteOff(off) => note(NOTE_OFF, off),
            EventKind::AllNotesOff => Self {
                kind: ALL_NOTES_OFF,
                ..base
            },
            EventKind::PitchBend { channel, value } => Self {
                kind: PITCH_BEND,
                channel: u32::from(*channel),
                value: f64::from(*value),
                ..base
            },
            EventKind::Param { id, value } => Self {
                kind: PARAM,
                id: id.0,
                value: *value,
                ..base
            },
            EventKind::NoteExpression(expression) => Self {
                kind: match expression.kind {
                    ExpressionKind::Bend => NOTE_BEND,
                    ExpressionKind::Pressure => NOTE_PRESSURE,
                    ExpressionKind::Timbre => NOTE_TIMBRE,
                },
                id: u32::from(expression.key),
                channel: u32::from(expression.channel),
                note_id: expression.note_id.unwrap_or_default(),
                has_note_id: u32::from(expression.note_id.is_some()),
                value: f64::from(expression.value),
                ..base
            },
        }
    }

    /// A note expression of `kind`, or `None` when its key or channel is out
    /// of range.
    fn expression(&self, kind: ExpressionKind) -> Option<EventKind> {
        Some(EventKind::NoteExpression(NoteExpressionEvent {
            key: u8::try_from(self.id).ok()?,
            channel: u8::try_from(self.channel).ok()?,
            note_id: (self.has_note_id != 0).then_some(self.note_id),
            kind,
            value: self.value as f32,
        }))
    }

    /// The event, or `None` when its numbers make none.
    fn decode(&self, frames: usize) -> Option<Event> {
        let note = || {
            Some(NoteEvent {
                key: u8::try_from(self.id).ok()?,
                velocity: self.value as f32,
                channel: u8::try_from(self.channel).ok()?,
                note_id: (self.has_note_id != 0).then_some(self.note_id),
                glide: NoteGlide::Off,
                fine_pitch: self.fine_pitch as f32,
            })
        };
        let kind = match self.kind {
            NOTE_ON => EventKind::NoteOn(note()?),
            NOTE_OFF => EventKind::NoteOff(note()?),
            ALL_NOTES_OFF => EventKind::AllNotesOff,
            PITCH_BEND => EventKind::PitchBend {
                channel: u8::try_from(self.channel).ok()?,
                value: self.value as f32,
            },
            PARAM => EventKind::Param {
                id: ParamId(self.id),
                value: self.value,
            },
            NOTE_BEND => self.expression(ExpressionKind::Bend)?,
            NOTE_PRESSURE => self.expression(ExpressionKind::Pressure)?,
            NOTE_TIMBRE => self.expression(ExpressionKind::Timbre)?,
            _ => return None,
        };
        Some(Event {
            offset: self.offset.min(frames.saturating_sub(1) as u32),
            kind,
        })
    }

    /// The same event at the start of a block.
    pub(super) fn at_start(self) -> Self {
        Self { offset: 0, ..self }
    }
}

/// Both ends of the ring. One thread of the app and one of the helper use it.
pub(super) struct Shared {
    mapping: Mapping,
    max_frames: usize,
}

const fn round_up(bytes: usize, to: usize) -> usize {
    bytes.div_ceil(to) * to
}

const ALIGN: usize = align_of::<Counter>();
const HEADER_BYTES: usize = round_up(size_of::<Header>(), ALIGN);

fn block_bytes(max_frames: usize) -> usize {
    round_up(
        size_of::<BlockEvents>() + BUFFERS * max_frames * size_of::<f32>(),
        ALIGN,
    )
}

fn total_bytes(max_frames: usize) -> usize {
    HEADER_BYTES + RING_BLOCKS as usize * block_bytes(max_frames)
}

impl Shared {
    /// New memory called `name` for blocks of up to `max_frames`.
    pub(super) fn create(name: &str, max_frames: usize) -> io::Result<Self> {
        let mapping = Mapping::create(name, total_bytes(max_frames))?;
        Ok(Self {
            mapping,
            max_frames,
        })
    }

    /// The memory the app made with the same `max_frames`.
    pub(super) fn open(name: &str, max_frames: usize) -> io::Result<Self> {
        let mapping = Mapping::open(name, total_bytes(max_frames))?;
        Ok(Self {
            mapping,
            max_frames,
        })
    }

    fn header(&self) -> &Header {
        // SAFETY: the mapping starts page aligned with a zeroed `Header`, which
        // holds only atomics.
        unsafe { &*self.mapping.base().cast::<Header>() }
    }

    /// Blocks asked for so far.
    pub(super) fn requested(&self) -> u64 {
        self.header().request.number.load(Ordering::Acquire)
    }

    /// Blocks rendered so far.
    pub(super) fn replied(&self) -> u64 {
        self.header().reply.number.load(Ordering::Acquire)
    }

    /// Waits until block `number` is rendered. App only. Returns false at
    /// `deadline`, or when `gone` says the helper ended.
    pub(super) fn wait_for_reply(
        &self,
        number: u64,
        deadline: Instant,
        gone: impl Fn() -> bool,
    ) -> bool {
        self.header().reply.wait(number, deadline, gone)
    }

    /// Waits until block `number` is asked for. Helper only. Returns false
    /// when `stop` returns true.
    pub(super) fn wait_for_request(&self, number: u64, stop: impl Fn() -> bool) -> bool {
        loop {
            let look = Instant::now() + LOOK_INTERVAL;
            if self.header().request.wait(number, look, &stop) {
                return true;
            }
            if stop() {
                return false;
            }
        }
    }

    /// Latency in frames after the last rendered block.
    pub(super) fn latency(&self) -> u32 {
        self.header().latency.load(Ordering::Relaxed)
    }

    pub(super) fn set_latency(&self, frames: u32) {
        self.header().latency.store(frames, Ordering::Relaxed);
    }

    fn block(&self, number: u64) -> *mut BlockEvents {
        let place = (number % RING_BLOCKS) as usize;
        // SAFETY: `total_bytes` leaves room for every place after the header.
        unsafe {
            self.mapping
                .base()
                .add(HEADER_BYTES + place * block_bytes(self.max_frames))
                .cast()
        }
    }

    fn buffer(&self, number: u64, index: usize) -> *mut f32 {
        // SAFETY: `block_bytes` leaves room for every buffer after the events.
        unsafe {
            self.block(number)
                .add(1)
                .cast::<f32>()
                .add(index * self.max_frames)
        }
    }

    /// Writes block `number` and asks for it. `kept` goes before the events of
    /// `block`. App only, and only while fewer than `RING_BLOCKS` blocks wait.
    pub(super) fn post(
        &self,
        number: u64,
        block: &ProcessBlock<'_>,
        frames: usize,
        kept: &[WireEvent],
        reset: bool,
    ) {
        let frames = frames.min(self.max_frames);
        let place = self.block(number);
        let mut count = 0;
        let events = kept
            .iter()
            .copied()
            .chain(block.events.iter().map(WireEvent::encode))
            .take(RING_EVENTS);
        for event in events {
            // SAFETY: the app owns this place, and `count < RING_EVENTS`.
            unsafe {
                (&raw mut (*place).events)
                    .cast::<WireEvent>()
                    .add(count)
                    .write(event);
            }
            count += 1;
        }
        let mut flags = 0;
        if block.transport.playing {
            flags |= FLAG_PLAYING;
        }
        if reset {
            flags |= FLAG_RESET;
        }
        let sidechain = block.sidechain.iter().flatten();
        if block.sidechain.is_some() {
            flags |= FLAG_SIDECHAIN;
        }
        let sources = block.inputs.iter().zip(INPUTS..);
        for (source, index) in sources.chain(sidechain.zip(SIDECHAIN..)) {
            let source = &source[..frames];
            // SAFETY: the app owns this place, and a buffer holds `max_frames`.
            unsafe {
                self.buffer(number, index)
                    .copy_from_nonoverlapping(source.as_ptr(), frames);
            }
        }
        let head = BlockHead {
            frames: frames as u32,
            flags,
            events: count as u32,
            beats_per_bar: u32::from(block.transport.beats_per_bar),
            tempo: block.transport.tempo,
            position_beats: block.transport.position_beats,
        };
        // SAFETY: the app owns this place until the store below.
        unsafe { (&raw mut (*place).head).write(head) };
        self.header().request.raise(number);
    }

    /// Copies the output of block `number` into `outputs`. App only, once
    /// `replied() >= number` and before the place is used again.
    pub(super) fn read_output(
        &self,
        number: u64,
        outputs: &mut [&mut [f32]; CHANNELS],
        frames: usize,
    ) {
        let frames = frames.min(self.max_frames);
        for (output, index) in outputs.iter_mut().zip(OUTPUTS..) {
            let output = &mut output[..frames];
            // SAFETY: the app owns this place, and a buffer holds `max_frames`.
            unsafe {
                output
                    .as_mut_ptr()
                    .copy_from_nonoverlapping(self.buffer(number, index), frames);
            }
        }
    }

    /// Runs `render` on block `number`, then hands it back. `events` is
    /// scratch. The first argument of `render` says whether to reset first.
    /// Helper only, for each requested number in order.
    pub(super) fn render(
        &self,
        number: u64,
        events: &mut Vec<Event>,
        render: impl FnOnce(bool, &mut ProcessBlock<'_>),
    ) {
        let place = self.block(number);
        // SAFETY: the helper owns this place until `finish`.
        let head = unsafe { (&raw const (*place).head).read() };
        let frames = (head.frames as usize).min(self.max_frames);
        events.clear();
        for index in 0..(head.events as usize).min(RING_EVENTS) {
            // SAFETY: as above, and `index < RING_EVENTS`.
            let event = unsafe {
                (&raw const (*place).events)
                    .cast::<WireEvent>()
                    .add(index)
                    .read()
            };
            events.extend(event.decode(frames));
        }
        // SAFETY: the helper owns this place, every buffer holds `max_frames`
        // initialized floats, and each buffer is borrowed once.
        let input = |index| unsafe {
            std::slice::from_raw_parts(self.buffer(number, index).cast_const(), frames)
        };
        // SAFETY: as above.
        let output =
            |index| unsafe { std::slice::from_raw_parts_mut(self.buffer(number, index), frames) };
        let mut block = ProcessBlock {
            frames,
            inputs: [input(INPUTS), input(INPUTS + 1)],
            outputs: [output(OUTPUTS), output(OUTPUTS + 1)],
            sidechain: (head.flags & FLAG_SIDECHAIN != 0)
                .then(|| [input(SIDECHAIN), input(SIDECHAIN + 1)]),
            events,
            transport: TransportInfo {
                playing: head.flags & FLAG_PLAYING != 0,
                tempo: head.tempo,
                position_beats: head.position_beats,
                beats_per_bar: u8::try_from(head.beats_per_bar).unwrap_or(u8::MAX),
            },
        };
        render(head.flags & FLAG_RESET != 0, &mut block);
        self.header().reply.raise(number);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test")]
mod tests {
    use super::*;

    #[test]
    fn events_survive_the_shared_form() {
        let note = NoteEvent {
            key: 60,
            velocity: 0.5,
            channel: 3,
            note_id: Some(0),
            glide: NoteGlide::Off,
            fine_pitch: -12.0,
        };
        for kind in [
            EventKind::NoteOn(note),
            EventKind::NoteOff(NoteEvent {
                note_id: None,
                ..note
            }),
            EventKind::AllNotesOff,
            EventKind::PitchBend {
                channel: 2,
                value: -0.5,
            },
            EventKind::Param {
                id: ParamId(9),
                value: 0.75,
            },
        ]
        .into_iter()
        .chain(ExpressionKind::ALL.map(|kind| {
            EventKind::NoteExpression(NoteExpressionEvent {
                key: 61,
                channel: 4,
                note_id: Some(7),
                kind,
                value: 0.25,
            })
        }))
        .chain([EventKind::NoteExpression(NoteExpressionEvent {
            key: 62,
            channel: 5,
            note_id: None,
            kind: ExpressionKind::Bend,
            value: -2.5,
        })]) {
            let event = Event { offset: 5, kind };
            assert_eq!(WireEvent::encode(&event).decode(64), Some(event));
        }
        let broken = WireEvent {
            kind: 99,
            ..WireEvent::default()
        };
        assert_eq!(broken.decode(64), None);
    }

    #[test]
    fn a_block_crosses_the_ring_and_wraps() {
        let name = format!("/fdaw-t{}", std::process::id());
        let app = Shared::create(&name, 32).unwrap();
        let helper = Shared::open(&name, 32).unwrap();
        super::super::sys::unlink_memory(&name);
        let input = [0.25_f32; 32];
        let mut scratch = Vec::new();
        for number in 1..=RING_BLOCKS * 2 + 1 {
            let (mut left, mut right) = ([0.0_f32; 32], [0.0_f32; 32]);
            let mut block = ProcessBlock {
                frames: 16,
                inputs: [&input, &input],
                outputs: [&mut left, &mut right],
                sidechain: None,
                events: &[],
                transport: TransportInfo {
                    tempo: 120.0,
                    ..TransportInfo::default()
                },
            };
            let kept = [WireEvent::encode(&Event {
                offset: 0,
                kind: EventKind::AllNotesOff,
            })];
            app.post(number, &block, 16, &kept, number == 1);
            assert_eq!(helper.requested(), number);
            helper.render(number, &mut scratch, |reset, block| {
                assert_eq!(reset, number == 1);
                assert_eq!((block.frames, block.events.len()), (16, 1));
                assert_eq!(block.transport.tempo, 120.0);
                assert!(block.sidechain.is_none());
                for (output, input) in block.outputs.iter_mut().zip(block.inputs) {
                    output.copy_from_slice(input);
                    output[0] = number as f32;
                }
            });
            assert_eq!(app.replied(), number);
            app.read_output(number, &mut block.outputs, 16);
            assert_eq!((left[0], left[15], left[16]), (number as f32, 0.25, 0.0));
            assert_eq!(right[15], 0.25);
        }
    }
}
