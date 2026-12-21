//! Delay lines for plugin delay compensation.
//!
//! Lines come from a pool sized for the delays in use. Each user (a bus
//! input, a track output, the metronome) gets a line only while it needs a
//! delay. A bigger or smaller pool is allocated on the UI thread when the
//! audio thread asks for one, and the old pool goes back the same way.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::{
    DEFAULT_DELAY_FRAMES, DEFAULT_DELAY_LINES, DELAY_CROSSFADE_SECONDS, DELAY_LINE_STEP,
    DELAY_RING_CAPACITY, MAX_DELAY_COMPENSATION_FRAMES, OUTPUT_CHANNELS,
};

type Frame = [f32; OUTPUT_CHANNELS];

/// Frames a delay change crossfades over at `sample_rate`.
pub(crate) fn crossfade_frames(sample_rate: u32) -> u32 {
    ((f64::from(sample_rate) * DELAY_CROSSFADE_SECONDS).round() as u32).max(1)
}

/// Where a path reads a delay line. A new delay fades in over the old one,
/// so a change does not click.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tap {
    delay: usize,
    /// The delay being faded out.
    from: usize,
    /// Frames of the fade still to play.
    left: u32,
}

impl Tap {
    /// The longest delay read, the old one included while it fades out.
    pub(crate) fn reach(self) -> usize {
        if self.left > 0 {
            self.delay.max(self.from)
        } else {
            self.delay
        }
    }

    /// Forgets the delay, for a path that played undelayed for want of a
    /// line.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Moves to `delay`, over `fade` frames unless `snap`. A change during a
    /// fade starts again from the newest delay.
    pub(crate) fn set(&mut self, delay: usize, fade: u32, snap: bool) {
        if snap {
            *self = Self {
                delay,
                from: delay,
                left: 0,
            };
        } else if delay != self.delay {
            *self = Self {
                delay,
                from: self.delay,
                left: fade,
            };
        }
    }
}

/// Lines in a pool and the longest delay each can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PoolSize {
    lines: usize,
    delay: usize,
}

impl PoolSize {
    /// The pool for `lines` lines of up to `delay` frames, rounded up so
    /// small changes keep the same pool, and never below the default. `users`
    /// caps the lines: nobody needs more than one each.
    fn fitting(lines: usize, delay: usize, users: usize) -> Self {
        Self {
            lines: lines
                .next_multiple_of(DELAY_LINE_STEP)
                .max(DEFAULT_DELAY_LINES)
                .min(users),
            delay: delay
                .min(MAX_DELAY_COMPENSATION_FRAMES)
                .next_power_of_two()
                .max(DEFAULT_DELAY_FRAMES),
        }
    }

    fn pack(self) -> u64 {
        ((self.lines as u64) << u32::BITS) | self.delay as u64
    }

    fn unpack(packed: u64) -> Self {
        Self {
            lines: (packed >> u32::BITS) as usize,
            delay: (packed & u64::from(u32::MAX)) as usize,
        }
    }
}

/// The samples of a pool.
pub(crate) struct DelayMemory {
    size: PoolSize,
    /// Frames per line: the delay plus one block.
    frames: usize,
    data: Box<[f32]>,
}

impl DelayMemory {
    /// Allocates. Not for the audio thread.
    fn new(size: PoolSize, max_block: usize) -> Self {
        let frames = size.delay + max_block;
        Self {
            size,
            frames,
            data: vec![0.0; size.lines * frames * OUTPUT_CHANNELS].into_boxed_slice(),
        }
    }

    fn line(&self, line: usize) -> &[Frame] {
        let len = self.frames * OUTPUT_CHANNELS;
        self.data[line * len..(line + 1) * len].as_chunks().0
    }

    fn line_mut(&mut self, line: usize) -> &mut [Frame] {
        let len = self.frames * OUTPUT_CHANNELS;
        self.data[line * len..(line + 1) * len].as_chunks_mut().0
    }
}

/// The UI thread's end: allocates the pool the audio thread asks for and
/// frees the one it hands back.
pub(crate) struct DelayFeeder {
    wanted: Arc<AtomicU64>,
    /// The size the audio thread uses now.
    held: Arc<AtomicU64>,
    sent: PoolSize,
    max_block: usize,
    to_audio: rtrb::Producer<DelayMemory>,
    from_audio: rtrb::Consumer<DelayMemory>,
}

impl DelayFeeder {
    pub(crate) fn service(&mut self) {
        while self.from_audio.pop().is_ok() {}
        let wanted = PoolSize::unpack(self.wanted.load(Ordering::Acquire));
        let held = PoolSize::unpack(self.held.load(Ordering::Acquire));
        // A pool that arrived after the wanted size moved on was handed
        // back unused, so an empty ring means it may need sending again.
        let in_flight = self.to_audio.slots() < DELAY_RING_CAPACITY;
        let resend = wanted == self.sent && !in_flight;
        if wanted != held && (wanted != self.sent || resend) && self.to_audio.slots() > 0 {
            let memory = DelayMemory::new(wanted, self.max_block);
            if self.to_audio.push(memory).is_ok() {
                self.sent = wanted;
            }
        }
    }
}

/// Interleaved stereo delay lines that advance together, one block at a
/// time. A block written at the current position can be read back up to the
/// pool's delay frames late.
pub(super) struct DelayLines {
    memory: DelayMemory,
    max_block: usize,
    /// Frame of every line where the current block starts.
    position: usize,
    /// Frames advanced so far.
    clock: u64,
    /// `clock` when each user got its line.
    born: Box<[u64]>,
    /// The line each user writes to.
    line_of: Box<[Option<usize>]>,
    /// The user each line belongs to.
    owner: Box<[Option<usize>]>,
    /// One block, for users without a line. They read back what they wrote.
    scratch: Box<[Frame]>,
    wanted: Arc<AtomicU64>,
    /// The size of `memory`, for the feeder.
    held: Arc<AtomicU64>,
    incoming: rtrb::Consumer<DelayMemory>,
    outgoing: rtrb::Producer<DelayMemory>,
}

impl DelayLines {
    /// Lines for `users`, and the feeder that sizes them.
    pub(super) fn new(users: usize, max_block: usize) -> (Self, DelayFeeder) {
        let size = PoolSize::fitting(0, 0, users);
        let wanted = Arc::new(AtomicU64::new(size.pack()));
        let held = Arc::new(AtomicU64::new(size.pack()));
        let (to_audio, incoming) = rtrb::RingBuffer::new(DELAY_RING_CAPACITY);
        let (outgoing, from_audio) = rtrb::RingBuffer::new(DELAY_RING_CAPACITY);
        let lines = Self {
            memory: DelayMemory::new(size, max_block),
            max_block,
            position: 0,
            clock: 0,
            born: vec![0; users].into_boxed_slice(),
            line_of: vec![None; users].into_boxed_slice(),
            owner: vec![None; users].into_boxed_slice(),
            scratch: vec![[0.0; OUTPUT_CHANNELS]; max_block].into_boxed_slice(),
            wanted: Arc::clone(&wanted),
            held: Arc::clone(&held),
            incoming,
            outgoing,
        };
        let feeder = DelayFeeder {
            wanted,
            held,
            sent: size,
            max_block,
            to_audio,
            from_audio,
        };
        (lines, feeder)
    }

    /// Bytes of delay memory in use.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        std::mem::size_of_val(&*self.memory.data)
    }

    /// Longest delay a line can hold now.
    #[cfg(test)]
    pub(super) fn capacity(&self) -> usize {
        self.memory.size.delay
    }

    pub(super) fn has_line(&self, user: usize) -> bool {
        self.line_of[user].is_some()
    }

    /// Where a user's next block goes.
    fn target(&mut self, user: usize, frames: usize) -> impl Iterator<Item = &mut Frame> {
        let position = self.position;
        let (before, after) = match self.line_of[user] {
            Some(line) => self.memory.line_mut(line).split_at_mut(position),
            None => (&mut [][..], &mut self.scratch[..]),
        };
        after.iter_mut().chain(before.iter_mut()).take(frames)
    }

    /// Stores an interleaved block for a user, starting at the current position.
    pub(super) fn write(&mut self, user: usize, block: &[f32]) {
        let frames = block.len() / OUTPUT_CHANNELS;
        let block = block.as_chunks::<OUTPUT_CHANNELS>().0;
        for (slot, frame) in self.target(user, frames).zip(block) {
            *slot = *frame;
        }
    }

    /// Stores a mono block on both channels.
    pub(super) fn write_mono(&mut self, user: usize, block: &[f32]) {
        for (slot, sample) in self.target(user, block.len()).zip(block) {
            *slot = [*sample; OUTPUT_CHANNELS];
        }
    }

    /// `frames` frames of a user's line, `delay` frames behind the current
    /// block. Delays longer than the line are shortened, and a user without
    /// a line reads back its last block.
    pub(super) fn read(
        &self,
        user: usize,
        delay: usize,
        frames: usize,
    ) -> impl Iterator<Item = &Frame> {
        let (stored, start) = match self.line_of[user] {
            Some(line) => {
                let total = self.memory.frames;
                let delay = delay.min(total.saturating_sub(frames));
                (
                    self.memory.line(line),
                    (self.position + total - delay) % total,
                )
            }
            None => (&self.scratch[..], 0),
        };
        stored[start..].iter().chain(&stored[..start]).take(frames)
    }

    /// The block a user without a line just wrote, when reading it through
    /// `tap` would give it back unchanged: no line and no fade under way.
    /// Lets callers skip the per-frame work of `read_tap`.
    pub(super) fn written(&self, user: usize, tap: &Tap, frames: usize) -> Option<&[Frame]> {
        (self.line_of[user].is_none() && tap.left == 0).then(|| &self.scratch[..frames])
    }

    /// Whether a user's line holds `delay` frames of history. A new line
    /// starts empty.
    fn holds(&self, user: usize, delay: usize) -> bool {
        self.line_of[user].is_none() || self.clock - self.born[user] >= delay as u64
    }

    /// `frames` frames read through `tap`, crossfading from its old delay
    /// to the new one while a fade of `fade` frames is under way. The fade
    /// waits until the line holds the new delay, so it never fades into
    /// silence that was never played.
    pub(super) fn read_tap(
        &self,
        user: usize,
        tap: &mut Tap,
        frames: usize,
        fade: u32,
    ) -> impl Iterator<Item = Frame> {
        let waiting = tap.left > 0 && !self.holds(user, tap.delay);
        let left = if waiting { u32::MAX } else { tap.left };
        if !waiting {
            tap.left = left.saturating_sub(u32::try_from(frames).unwrap_or(u32::MAX));
        }
        let fade = if waiting {
            1.0
        } else {
            fade.max(left).max(1) as f32
        };
        self.read(user, tap.from, frames)
            .zip(self.read(user, tap.delay, frames))
            .zip(0_u32..)
            .map(move |((old, new), index)| {
                let remaining = left.saturating_sub(index);
                if remaining == 0 {
                    return *new;
                }
                let old_gain = (remaining as f32 / fade).min(1.0);
                std::array::from_fn(|channel| {
                    old[channel] * old_gain + new[channel] * (1.0 - old_gain)
                })
            })
    }

    /// Moves every line past a block of `frames`.
    pub(super) fn advance(&mut self, frames: usize) {
        self.position = (self.position + frames) % self.memory.frames;
        self.clock += frames as u64;
    }

    /// Gives a line to every user with a delay in `delays` and takes back
    /// the others. Users that keep a line keep its history; new lines start
    /// silent. Asks for a different pool when this one does not fit; until
    /// it arrives, users left without a line play undelayed.
    pub(super) fn assign(&mut self, delays: &[usize]) {
        let mut needed = 0;
        let mut longest = 0;
        for (user, &delay) in delays.iter().enumerate() {
            if delay > 0 {
                needed += 1;
                longest = longest.max(delay);
            } else if let Some(line) = self.line_of[user].take() {
                self.owner[line] = None;
            }
        }
        let wanted = PoolSize::fitting(needed, longest, self.owner.len());
        self.wanted.store(wanted.pack(), Ordering::Release);
        let mut free = 0;
        for (user, &delay) in delays.iter().enumerate() {
            if delay == 0 || self.line_of[user].is_some() {
                continue;
            }
            while free < self.memory.size.lines && self.owner[free].is_some() {
                free += 1;
            }
            if free == self.memory.size.lines {
                break;
            }
            self.owner[free] = Some(user);
            self.line_of[user] = Some(free);
            self.born[user] = self.clock;
            self.memory.line_mut(free).fill([0.0; OUTPUT_CHANNELS]);
        }
    }

    /// Switches to a pool the UI thread sent, if one is waiting and the old
    /// one can be handed back. Returns whether it switched.
    pub(super) fn adopt(&mut self) -> bool {
        if self.outgoing.slots() == 0 {
            return false;
        }
        let Ok(memory) = self.incoming.pop() else {
            return false;
        };
        self.switch(memory)
    }

    /// Allocates the wanted pool now. For offline rendering only.
    pub(super) fn fit_now(&mut self) -> bool {
        let wanted = PoolSize::unpack(self.wanted.load(Ordering::Acquire));
        wanted != self.memory.size && self.switch(DelayMemory::new(wanted, self.max_block))
    }

    /// Moves every line into `memory`, keeping the most recent frames, and
    /// hands the old pool back.
    fn switch(&mut self, mut memory: DelayMemory) -> bool {
        let wanted = PoolSize::unpack(self.wanted.load(Ordering::Acquire));
        if memory.size != wanted {
            // Asked for before the wanted size changed again.
            self.discard(memory);
            return false;
        }
        let old_frames = self.memory.frames;
        let keep = old_frames.min(memory.frames);
        let mut next = 0;
        self.owner.fill(None);
        for user in 0..self.line_of.len() {
            let Some(old) = self.line_of[user] else {
                continue;
            };
            if next == memory.size.lines {
                self.line_of[user] = None;
                continue;
            }
            let from = self.memory.line(old);
            let to = memory.line_mut(next);
            let new_frames = to.len();
            for index in 0..keep {
                to[(new_frames - keep + index) % new_frames] =
                    from[(self.position + old_frames - keep + index) % old_frames];
            }
            self.line_of[user] = Some(next);
            self.owner[next] = Some(user);
            next += 1;
        }
        self.position = 0;
        self.held.store(memory.size.pack(), Ordering::Release);
        let old = std::mem::replace(&mut self.memory, memory);
        self.discard(old);
        true
    }

    fn discard(&mut self, memory: DelayMemory) {
        // `adopt` checked for room. Offline, dropping here is fine.
        drop(self.outgoing.push(memory));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_come_back_late_across_the_wrap() {
        let (mut lines, _feeder) = DelayLines::new(2, 2);
        lines.assign(&[0, 3]);
        let total = lines.memory.frames;
        let mut seen = Vec::new();
        for block in 0..(total + 6) {
            let value = block as f32;
            lines.write(1, &[value, -value, value + 0.5, -value - 0.5]);
            seen.extend(lines.read(1, 3, 2).map(|frame| frame[0]));
            lines.advance(2);
        }
        // Three frames late: zeros first, then the written frames in order.
        assert_eq!(seen[..6], [0.0, 0.0, 0.0, 0.0, 0.5, 1.0]);
        let last = seen.len() - 2;
        assert_eq!(seen[last], (total + 3) as f32 + 0.5);
    }

    #[test]
    fn a_zero_delay_reads_the_block_just_written() {
        let (mut lines, _feeder) = DelayLines::new(1, 2);
        lines.assign(&[4]);
        lines.advance(5);
        lines.write(0, &[1.0, 2.0, 3.0, 4.0]);
        let frames: Vec<_> = lines.read(0, 0, 2).copied().collect();
        assert_eq!(frames, [[1.0, 2.0], [3.0, 4.0]]);
    }

    #[test]
    fn a_tap_fades_from_the_old_delay_to_the_new() {
        let (mut lines, _feeder) = DelayLines::new(1, 4);
        lines.assign(&[8]);
        let mut tap = Tap::default();
        tap.set(8, 4, true);
        // Frame `n` holds `n`, so a read shows its delay.
        for block in 0..4 {
            let values: Vec<f32> = (0..4)
                .flat_map(|frame| [(block * 4 + frame) as f32; 2])
                .collect();
            lines.write(0, &values);
            lines.advance(4);
        }
        lines.write(0, &[16.0, 16.0, 17.0, 17.0, 18.0, 18.0, 19.0, 19.0]);
        tap.set(0, 4, false);
        let faded: Vec<f32> = lines.read_tap(0, &mut tap, 4, 4).map(|f| f[0]).collect();
        // From 8 frames late (8, 9, 10, 11) to none (16, 17, 18, 19).
        assert_eq!(faded, [8.0, 11.0, 14.0, 17.0]);
        assert_eq!(tap.reach(), 0);
    }

    #[test]
    fn a_user_without_a_line_reads_back_its_block() {
        let (mut lines, _feeder) = DelayLines::new(1, 2);
        lines.write(0, &[1.0, 2.0, 3.0, 4.0]);
        let frames: Vec<_> = lines.read(0, 7, 2).copied().collect();
        assert_eq!(frames, [[1.0, 2.0], [3.0, 4.0]]);
    }

    #[test]
    fn a_bigger_pool_arrives_from_the_feeder_and_keeps_history() {
        let users = 3;
        let (mut lines, mut feeder) = DelayLines::new(users, 1);
        let long = DEFAULT_DELAY_FRAMES + 1;
        lines.assign(&[1, 0, long]);
        assert_eq!(lines.capacity(), DEFAULT_DELAY_FRAMES);
        for frame in 0..10 {
            lines.write(0, &[frame as f32, 0.0]);
            lines.advance(1);
        }
        feeder.service();
        assert!(lines.adopt());
        assert!(lines.capacity() >= long);
        lines.assign(&[1, 0, long]);
        lines.write(0, &[10.0, 0.0]);
        let back: Vec<_> = lines.read(0, 5, 1).map(|frame| frame[0]).collect();
        assert_eq!(back, [5.0]);
        // The old pool comes back to the feeder to be freed.
        feeder.service();
        assert_eq!(feeder.from_audio.slots(), 0);
    }

    #[test]
    fn a_pool_that_went_stale_is_sent_again_when_wanted_again() {
        let (mut lines, mut feeder) = DelayLines::new(3, 1);
        let longer = [0, 0, DEFAULT_DELAY_FRAMES + 1];
        let longest = [0, 0, DEFAULT_DELAY_FRAMES * 4 + 1];
        lines.assign(&longer);
        feeder.service();
        lines.assign(&longest);
        // The first pool arrives too late and goes back unused.
        assert!(!lines.adopt());
        lines.assign(&longer);
        feeder.service();
        assert!(lines.adopt());
        assert!(lines.capacity() > DEFAULT_DELAY_FRAMES);
        // Nothing more is sent once the audio thread holds what it wants.
        feeder.service();
        assert!(!lines.adopt());
    }
}
