use super::expression::VoiceExpression;
use crate::{NoteEvent, NoteExpressionEvent};

const POLYPHONY: usize = 16;

pub(in crate::builtin) fn matches_note(start: NoteEvent, end: NoteEvent) -> bool {
    match end.note_id {
        Some(id) => start.note_id == Some(id),
        None => start.channel == end.channel && start.key == end.key,
    }
}

#[derive(Clone, Copy, Default)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone, Copy, Default)]
pub(in crate::builtin) struct Envelope {
    stage: Stage,
    level: f64,
    release_level: f64,
}

#[derive(Clone, Copy)]
pub(in crate::builtin) struct Adsr {
    attack_step: f64,
    decay_step: f64,
    sustain: f64,
    release_rate: f64,
}

impl Adsr {
    pub(in crate::builtin) fn new([attack, decay, sustain, release]: [f64; 4], rate: f64) -> Self {
        let step = |ms: f64| 1.0 / (ms * 0.001 * rate).max(1.0);
        Self {
            attack_step: step(attack),
            decay_step: step(decay),
            sustain,
            release_rate: step(release),
        }
    }
}

impl Envelope {
    pub(in crate::builtin) fn active(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    pub(in crate::builtin) fn released(&self) -> bool {
        matches!(self.stage, Stage::Release)
    }

    pub(in crate::builtin) fn trigger(&mut self) {
        self.stage = Stage::Attack;
    }

    pub(in crate::builtin) fn release(&mut self) {
        if self.active() && !self.released() {
            self.stage = Stage::Release;
            self.release_level = self.level;
        }
    }

    pub(in crate::builtin) fn next(&mut self, adsr: Adsr) -> f64 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level = (self.level + adsr.attack_step).min(1.0);
                if self.level >= 1.0 {
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                self.level =
                    (self.level - adsr.decay_step * (1.0 - adsr.sustain)).max(adsr.sustain);
                if self.level <= adsr.sustain {
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = adsr.sustain,
            Stage::Release => {
                self.level -= self.release_level * adsr.release_rate;
                if self.level <= 1e-10 {
                    *self = Self::default();
                }
            }
        }
        self.level
    }
}

pub(in crate::builtin) struct Slot<T> {
    pub note: Option<NoteEvent>,
    pub amp: Envelope,
    pub data: T,
    pub expression: VoiceExpression,
    age: u64,
}

impl<T: Default> Default for Slot<T> {
    fn default() -> Self {
        Self {
            note: None,
            amp: Envelope::default(),
            data: T::default(),
            expression: VoiceExpression::default(),
            age: 0,
        }
    }
}

pub(in crate::builtin) struct Voices<T> {
    pub slots: [Slot<T>; POLYPHONY],
    age: u64,
}

impl<T: Default> Default for Voices<T> {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| Slot::default()),
            age: 0,
        }
    }
}

impl<T: Default> Voices<T> {
    pub(in crate::builtin) fn start(&mut self, note: NoteEvent, limit: usize) -> &mut Slot<T> {
        let slots = &mut self.slots[..limit.clamp(1, POLYPHONY)];
        let index = slots
            .iter()
            .enumerate()
            .min_by_key(|(_, slot)| (slot.amp.active(), !slot.amp.released(), slot.age))
            .map_or(0, |(index, _)| index);
        self.age = self.age.saturating_add(1);
        let slot = &mut slots[index];
        *slot = Slot {
            note: Some(note),
            age: self.age,
            ..Slot::default()
        };
        slot.amp.trigger();
        slot
    }

    /// Bends or shapes the held voice of one note. A released voice keeps
    /// its last expression: a new note may already reuse its id.
    pub(in crate::builtin) fn express(&mut self, event: &NoteExpressionEvent) {
        for slot in &mut self.slots {
            if slot.amp.active()
                && !slot.amp.released()
                && slot.note.is_some_and(|note| event.is_for(&note))
            {
                slot.expression.apply(event);
            }
        }
    }

    pub(in crate::builtin) fn release(&mut self, note: Option<NoteEvent>) {
        for slot in &mut self.slots {
            if note.is_none_or(|end| slot.note.is_some_and(|start| matches_note(start, end))) {
                slot.amp.release();
            }
        }
    }
}
