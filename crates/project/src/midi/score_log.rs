//! FL Studio's score logger: a rolling log of notes played on MIDI inputs,
//! turned into pattern notes on request.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use studio_core::{Bpm, PPQ, SECONDS_PER_MINUTE, Tick};

use super::config::{DATA_MAX, SCORE_LOG_KEEP, SCORE_LOG_MAX_EVENTS};
use super::types::MidiNote;

/// One logged key press or release.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Logged {
    at: Instant,
    key: u8,
    /// `Some` for a press, with its velocity 0.0 to 1.0.
    velocity: Option<f32>,
}

/// Notes played in the last `SCORE_LOG_KEEP`, at most
/// `SCORE_LOG_MAX_EVENTS` presses and releases.
#[derive(Debug, Clone, Default)]
pub struct ScoreLog {
    events: VecDeque<Logged>,
}

impl ScoreLog {
    /// Logs a key press.
    pub fn note_on(&mut self, key: u8, velocity: f32, at: Instant) {
        self.push(Logged {
            at,
            key: key.min(DATA_MAX),
            velocity: Some(velocity.clamp(0.0, 1.0)),
        });
    }

    /// Logs a key release.
    pub fn note_off(&mut self, key: u8, at: Instant) {
        self.push(Logged {
            at,
            key: key.min(DATA_MAX),
            velocity: None,
        });
    }

    /// Whether nothing is logged.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    fn push(&mut self, event: Logged) {
        self.events.push_back(event);
        while self.events.len() > SCORE_LOG_MAX_EVENTS {
            self.events.pop_front();
        }
        while self
            .events
            .front()
            .is_some_and(|first| event.at.saturating_duration_since(first.at) > SCORE_LOG_KEEP)
        {
            self.events.pop_front();
        }
    }

    /// Notes pressed in the `window` before `now` (the whole log when
    /// `None`), at `bpm`, with the first note at tick 0. Keys still held end
    /// at `now`; releases whose press is outside the window are ignored.
    pub fn notes(&self, now: Instant, window: Option<Duration>, bpm: Bpm) -> Vec<MidiNote> {
        let since = window.and_then(|window| now.checked_sub(window));
        let mut held: HashMap<u8, VecDeque<(Instant, f32)>> = HashMap::new();
        let mut spans: Vec<(Instant, Instant, u8, f32)> = Vec::new();
        for event in &self.events {
            if event.at > now {
                break;
            }
            match event.velocity {
                Some(velocity) if since.is_none_or(|since| event.at >= since) => {
                    held.entry(event.key)
                        .or_default()
                        .push_back((event.at, velocity));
                }
                Some(_) => {}
                None => {
                    if let Some((start, velocity)) =
                        held.get_mut(&event.key).and_then(VecDeque::pop_front)
                    {
                        spans.push((start, event.at, event.key, velocity));
                    }
                }
            }
        }
        for (key, starts) in held {
            spans.extend(
                starts
                    .into_iter()
                    .map(|(start, velocity)| (start, now, key, velocity)),
            );
        }
        let Some(first) = spans.iter().map(|span| span.0).min() else {
            return Vec::new();
        };
        let ticks_per_second = bpm.clamped().0 / SECONDS_PER_MINUTE * f64::from(PPQ);
        let tick = |at: Instant| -> u64 {
            (at.saturating_duration_since(first).as_secs_f64() * ticks_per_second).round() as u64
        };
        let mut notes: Vec<MidiNote> = spans
            .into_iter()
            .map(|(start, end, key, velocity)| {
                let start_tick = tick(start);
                MidiNote {
                    start: Tick(start_tick),
                    length: Tick(tick(end).saturating_sub(start_tick).max(1)),
                    key,
                    velocity,
                }
            })
            .collect();
        notes.sort_by_key(|note| (note.start, note.key));
        notes
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]

    use super::*;

    fn secs(value: f64) -> Duration {
        Duration::from_secs_f64(value)
    }

    #[test]
    fn dump_timing_follows_the_tempo_and_starts_at_the_first_note() {
        let base = Instant::now();
        let mut log = ScoreLog::default();
        // 120 BPM: one quarter note (96 ticks) is half a second.
        log.note_on(60, 0.5, base + secs(10.0));
        log.note_off(60, base + secs(10.5));
        log.note_on(64, 1.0, base + secs(10.25));
        log.note_off(64, base + secs(10.375));
        log.note_on(67, 0.8, base + secs(11.0));
        let now = base + secs(12.0);
        let notes = log.notes(now, None, Bpm(120.0));
        let got: Vec<_> = notes
            .iter()
            .map(|note| (note.start.0, note.length.0, note.key))
            .collect();
        assert_eq!(got, vec![(0, 96, 60), (48, 24, 64), (192, 192, 67)]);
        assert_eq!(notes[0].velocity, 0.5);
        let slower = log.notes(now, None, Bpm(60.0));
        assert_eq!((slower[2].start.0, slower[2].length.0), (96, 96));
    }

    #[test]
    fn the_window_drops_older_presses_and_their_releases() {
        let base = Instant::now();
        let mut log = ScoreLog::default();
        log.note_on(50, 0.5, base);
        log.note_off(50, base + secs(1.0));
        log.note_on(60, 0.5, base + secs(100.0));
        log.note_off(60, base + secs(101.0));
        let now = base + secs(110.0);
        let recent = log.notes(now, Some(secs(60.0)), Bpm(120.0));
        assert_eq!(recent.len(), 1);
        assert_eq!((recent[0].key, recent[0].start.0), (60, 0));
        assert_eq!(log.notes(now, None, Bpm(120.0)).len(), 2);
        assert!(log.notes(now, Some(secs(1.0)), Bpm(120.0)).is_empty());
    }

    #[test]
    fn the_log_forgets_old_and_excess_events() {
        let base = Instant::now();
        let mut log = ScoreLog::default();
        log.note_on(40, 0.5, base);
        log.note_off(40, base + secs(1.0));
        log.note_on(41, 0.5, base + SCORE_LOG_KEEP + secs(2.0));
        assert_eq!(log.events.len(), 1);
        for index in 0..SCORE_LOG_MAX_EVENTS + 10 {
            log.note_on(
                60,
                0.5,
                base + SCORE_LOG_KEEP + secs(3.0 + index as f64 * 1e-4),
            );
        }
        assert_eq!(log.events.len(), SCORE_LOG_MAX_EVENTS);
        log.clear();
        assert!(log.is_empty());
    }
}
