//! The per-channel arpeggiator. Every buffer is allocated once, so holding
//! keys and firing steps never allocate on the audio thread.

use studio_core::{ArpDirection, ArpSettings, MAX_CHANNELS, PlaylistTrackId};

use crate::config::{ARP_END_SLACK_FRAMES, ARP_KEY_MAX, MAX_ARP_KEYS, MAX_ARP_POOL};

/// Semitones an arpeggio moves up per octave of its range.
const OCTAVE: u16 = 12;

/// One note the arpeggiator holds or plays.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ArpNote {
    pub(crate) key: u8,
    pub(crate) velocity: f32,
    /// Note-off velocity.
    pub(crate) release: f32,
    pub(crate) pan: f32,
    /// Playlist track that launched it in performance mode.
    pub(crate) owner: Option<PlaylistTrackId>,
}

#[derive(Debug, Clone, Copy, Default)]
struct HeldKey {
    note: ArpNote,
    /// Frames until the written note ends.
    remaining: u64,
}

/// The keys one channel holds and where its arpeggio is.
#[derive(Debug, Clone, Copy)]
struct Lane {
    keys: [HeldKey; MAX_ARP_KEYS],
    len: usize,
    /// Steps fired since the first key went down.
    step: u64,
    /// Frames until the next step.
    until_next: u64,
}

impl Default for Lane {
    fn default() -> Self {
        Self {
            keys: [HeldKey::default(); MAX_ARP_KEYS],
            len: 0,
            step: 0,
            until_next: 0,
        }
    }
}

/// A step due now: what to play and for how long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArpStep {
    pub(crate) channel: u32,
    pub(crate) note: ArpNote,
    pub(crate) frames: u64,
}

/// Arpeggiator state of every channel.
pub(crate) struct Arpeggiator {
    lanes: Vec<Lane>,
}

impl Arpeggiator {
    pub(crate) fn new() -> Self {
        Self {
            lanes: vec![Lane::default(); MAX_CHANNELS],
        }
    }

    /// Holds a written note for `frames`. The first key of a chord starts
    /// the arpeggio at the next `fire`. Keys beyond `MAX_ARP_KEYS` are
    /// ignored.
    pub(crate) fn hold(&mut self, channel: u32, note: ArpNote, frames: u64) {
        let Some(lane) = self.lanes.get_mut(channel as usize) else {
            return;
        };
        if frames == 0 {
            return;
        }
        // Keys about to end belong to the chord before: a new chord that
        // starts as they end, such as on a pattern loop, starts over.
        let mut index = 0;
        while index < lane.len {
            if lane.keys[index].remaining <= ARP_END_SLACK_FRAMES {
                lane.len -= 1;
                lane.keys[index] = lane.keys[lane.len];
            } else {
                index += 1;
            }
        }
        if let Some(held) = lane.keys[..lane.len]
            .iter_mut()
            .find(|held| held.note.key == note.key)
        {
            *held = HeldKey {
                note,
                remaining: frames,
            };
            return;
        }
        if lane.len == MAX_ARP_KEYS {
            return;
        }
        if lane.len == 0 {
            lane.step = 0;
            lane.until_next = 0;
        }
        lane.keys[lane.len] = HeldKey {
            note,
            remaining: frames,
        };
        lane.len += 1;
    }

    /// The step of `channel` if it is due now. `step_frames` is the length
    /// of a step. Keys with only `ARP_END_SLACK_FRAMES` left count as
    /// released, so rounding never adds a stray step at the end of a chord;
    /// a key shorter than a step still plays once.
    pub(crate) fn fire(
        &mut self,
        channel: u32,
        settings: &ArpSettings,
        step_frames: u64,
    ) -> Option<ArpStep> {
        let lane = self.lanes.get_mut(channel as usize)?;
        if lane.len == 0 || lane.until_next > 0 {
            return None;
        }
        let step_frames = step_frames.max(1);
        let mut held = [ArpNote::default(); MAX_ARP_KEYS];
        let mut count = 0;
        for key in &lane.keys[..lane.len] {
            if key.remaining > ARP_END_SLACK_FRAMES {
                held[count] = key.note;
                count += 1;
            }
        }
        lane.until_next = step_frames;
        let step = lane.step;
        lane.step += 1;
        let note = arp_note(settings, &held[..count], step, u64::from(channel))?;
        let frames = ((step_frames as f64 * f64::from(settings.gate)).round() as u64).max(1);
        Some(ArpStep {
            channel,
            note,
            frames,
        })
    }

    /// Frames until the next step of any channel holding keys.
    pub(crate) fn next_in(&self) -> Option<u64> {
        self.lanes
            .iter()
            .filter(|lane| lane.len > 0)
            .map(|lane| lane.until_next)
            .min()
    }

    /// Moves every lane `frames` on and lets go of keys whose notes ended.
    pub(crate) fn advance(&mut self, frames: u64) {
        for lane in self.lanes.iter_mut().filter(|lane| lane.len > 0) {
            lane.until_next = lane.until_next.saturating_sub(frames);
            let mut index = 0;
            while index < lane.len {
                let key = &mut lane.keys[index];
                key.remaining = key.remaining.saturating_sub(frames);
                if key.remaining == 0 {
                    lane.len -= 1;
                    lane.keys[index] = lane.keys[lane.len];
                } else {
                    index += 1;
                }
            }
        }
    }

    /// Lets go of the keys a launched track holds.
    pub(crate) fn release_owner(&mut self, owner: PlaylistTrackId) {
        for lane in &mut self.lanes {
            let mut index = 0;
            while index < lane.len {
                if lane.keys[index].note.owner == Some(owner) {
                    lane.len -= 1;
                    lane.keys[index] = lane.keys[lane.len];
                } else {
                    index += 1;
                }
            }
        }
    }

    /// Lets go of every key, for stop, seek and song changes.
    pub(crate) fn clear(&mut self) {
        for lane in &mut self.lanes {
            lane.len = 0;
        }
    }

    /// Rescales the time left when the tempo changes.
    pub(crate) fn stretch(&mut self, ratio: f64) {
        let scale = |frames: u64| (frames as f64 * ratio).round() as u64;
        for lane in self.lanes.iter_mut().filter(|lane| lane.len > 0) {
            lane.until_next = scale(lane.until_next);
            for key in &mut lane.keys[..lane.len] {
                key.remaining = scale(key.remaining).max(1);
            }
        }
    }

    /// Whether any channel holds keys.
    pub(crate) fn active(&self) -> bool {
        self.lanes.iter().any(|lane| lane.len > 0)
    }
}

/// A fixed-size mix of `seed` and `step`, for the random direction.
fn scramble(seed: u64, step: u64) -> u64 {
    // SplitMix64.
    let mut z = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(step)
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Position, out of `count`, that `direction` plays at `step`.
pub(crate) fn walk_index(direction: ArpDirection, step: u64, count: usize, seed: u64) -> usize {
    if count == 0 {
        return 0;
    }
    let n = count as u64;
    let index = match direction {
        ArpDirection::Off | ArpDirection::Up => step % n,
        ArpDirection::Down => n - 1 - step % n,
        ArpDirection::UpDown if n < 2 => 0,
        ArpDirection::UpDown => {
            let period = 2 * n - 2;
            let at = step % period;
            if at < n { at } else { period - at }
        }
        ArpDirection::Sticky => {
            let period = 2 * n;
            let at = step % period;
            if at < n { at } else { period - 1 - at }
        }
        ArpDirection::Random => scramble(seed, step) % n,
    };
    index as usize
}

/// The note an arpeggio over `held` plays at `step`, or `None` when nothing
/// is held or the key would be above MIDI range. Chord keys take the
/// velocity of the held key they are built on.
pub(crate) fn arp_note(
    settings: &ArpSettings,
    held: &[ArpNote],
    step: u64,
    seed: u64,
) -> Option<ArpNote> {
    let mut pool = [ArpNote::default(); MAX_ARP_POOL];
    let mut len = 0;
    let intervals = settings.chord.intervals();
    let intervals = if intervals.is_empty() {
        &[0][..]
    } else {
        intervals
    };
    for note in held {
        for interval in intervals {
            let key = u16::from(note.key) + u16::from(*interval);
            let Ok(key) = u8::try_from(key) else { continue };
            if key > ARP_KEY_MAX || len == MAX_ARP_POOL {
                continue;
            }
            // Keep the pool sorted and free of repeats.
            let at = pool[..len].partition_point(|other| other.key < key);
            if pool[..len].get(at).is_some_and(|other| other.key == key) {
                continue;
            }
            pool.copy_within(at..len, at + 1);
            pool[at] = ArpNote { key, ..*note };
            len += 1;
        }
    }
    if len == 0 {
        return None;
    }
    let range = usize::from(settings.range.max(1));
    let repeat = u64::from(settings.repeat.max(1));
    let index = walk_index(settings.direction, step / repeat, len * range, seed);
    let base = pool[index % len];
    let octave = u16::try_from(index / len).ok()?;
    let key = u16::from(base.key) + octave * OCTAVE;
    let key = u8::try_from(key).ok().filter(|key| *key <= ARP_KEY_MAX)?;
    Some(ArpNote { key, ..base })
}

#[cfg(test)]
mod tests {
    use studio_core::ArpChord;

    use super::*;

    fn held(keys: &[u8]) -> Vec<ArpNote> {
        keys.iter()
            .map(|&key| ArpNote {
                key,
                velocity: 0.8,
                release: 0.5,
                pan: 0.0,
                owner: None,
            })
            .collect()
    }

    fn sequence(settings: ArpSettings, keys: &[u8], steps: u64) -> Vec<u8> {
        let held = held(keys);
        (0..steps)
            .map(|step| arp_note(&settings, &held, step, 7).map_or(0, |note| note.key))
            .collect()
    }

    fn settings(direction: ArpDirection) -> ArpSettings {
        ArpSettings {
            direction,
            ..ArpSettings::default()
        }
    }

    // A chord written out of order, so sorting is tested too.
    const CHORD: [u8; 3] = [67, 60, 64];

    #[test]
    fn up_walks_low_to_high() {
        assert_eq!(
            sequence(settings(ArpDirection::Up), &CHORD, 6),
            [60, 64, 67, 60, 64, 67]
        );
    }

    #[test]
    fn down_walks_high_to_low() {
        assert_eq!(
            sequence(settings(ArpDirection::Down), &CHORD, 6),
            [67, 64, 60, 67, 64, 60]
        );
    }

    #[test]
    fn up_down_plays_the_ends_once() {
        assert_eq!(
            sequence(settings(ArpDirection::UpDown), &CHORD, 8),
            [60, 64, 67, 64, 60, 64, 67, 64]
        );
    }

    #[test]
    fn sticky_plays_the_ends_twice() {
        assert_eq!(
            sequence(settings(ArpDirection::Sticky), &CHORD, 8),
            [60, 64, 67, 67, 64, 60, 60, 64]
        );
    }

    #[test]
    fn random_stays_on_held_keys_and_repeats_for_a_seed() {
        let first = sequence(settings(ArpDirection::Random), &CHORD, 32);
        assert!(first.iter().all(|key| CHORD.contains(key)));
        assert_eq!(first, sequence(settings(ArpDirection::Random), &CHORD, 32));
        assert!(CHORD.iter().all(|key| first.contains(key)), "{first:?}");
    }

    #[test]
    fn range_adds_octaves_above() {
        let two_octaves = ArpSettings {
            range: 2,
            ..settings(ArpDirection::Up)
        };
        assert_eq!(sequence(two_octaves, &[60, 64], 5), [60, 64, 72, 76, 60]);
    }

    #[test]
    fn repeat_plays_each_key_several_times() {
        let twice = ArpSettings {
            repeat: 2,
            ..settings(ArpDirection::Up)
        };
        assert_eq!(sequence(twice, &[60, 64], 5), [60, 60, 64, 64, 60]);
    }

    #[test]
    fn chord_preset_builds_on_one_key() {
        let minor = ArpSettings {
            chord: ArpChord::Minor,
            ..settings(ArpDirection::Up)
        };
        assert_eq!(sequence(minor, &[57], 4), [57, 60, 64, 57]);
    }

    #[test]
    fn keys_above_midi_range_are_skipped() {
        let wide = ArpSettings {
            range: 2,
            ..settings(ArpDirection::Up)
        };
        assert_eq!(sequence(wide, &[120], 2), [120, 0]);
    }

    #[test]
    fn a_chord_steps_until_its_notes_end() {
        let mut arp = Arpeggiator::new();
        let up = settings(ArpDirection::Up);
        for note in held(&CHORD) {
            arp.hold(0, note, 400);
        }
        let mut played = Vec::new();
        loop {
            if let Some(step) = arp.fire(0, &up, 100) {
                assert_eq!(step.frames, 50);
                played.push(step.note.key);
            }
            let Some(next) = arp.next_in() else { break };
            arp.advance(next.max(1));
        }
        assert_eq!(played, [60, 64, 67, 60]);
        assert!(!arp.active());
    }

    #[test]
    fn a_note_shorter_than_a_step_plays_once() {
        let mut arp = Arpeggiator::new();
        let up = settings(ArpDirection::Up);
        arp.hold(0, held(&[62])[0], 30);
        assert_eq!(arp.fire(0, &up, 100).map(|step| step.note.key), Some(62));
        arp.advance(30);
        assert!(!arp.active());
    }

    #[test]
    fn a_chord_that_starts_as_the_last_ends_starts_over() {
        let mut arp = Arpeggiator::new();
        let up = settings(ArpDirection::Up);
        for note in held(&CHORD) {
            arp.hold(0, note, 301);
        }
        for _ in 0..3 {
            assert!(arp.fire(0, &up, 100).is_some());
            arp.advance(100);
        }
        // One frame of the old chord is left when the loop plays it again.
        for note in held(&CHORD) {
            arp.hold(0, note, 300);
        }
        arp.advance(1);
        assert_eq!(arp.fire(0, &up, 100).map(|step| step.note.key), Some(60));
    }
}
