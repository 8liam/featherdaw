//! The keys held now, for effects that notes switch.

/// Notes held at once; a full list drops its oldest.
const MAX_HELD: usize = 16;

/// MIDI notes held now with their velocities, oldest first. Fixed size, so
/// it never allocates.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct HeldNotes {
    notes: [(u8, f32); MAX_HELD],
    count: usize,
}

impl HeldNotes {
    /// Holds `key` as the newest note. A full list drops its oldest.
    pub(in crate::builtin) fn press(&mut self, key: u8, velocity: f32) {
        self.release(key);
        if self.count == MAX_HELD {
            self.notes.copy_within(1.., 0);
            self.count -= 1;
        }
        self.notes[self.count] = (key, velocity);
        self.count += 1;
    }

    pub(in crate::builtin) fn release(&mut self, key: u8) {
        if let Some(at) = self.notes[..self.count]
            .iter()
            .position(|(held, _)| *held == key)
        {
            self.notes.copy_within(at + 1..self.count, at);
            self.count -= 1;
        }
    }

    pub(in crate::builtin) fn clear(&mut self) {
        self.count = 0;
    }

    pub(in crate::builtin) fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Newest first.
    pub(in crate::builtin) fn newest(&self) -> impl Iterator<Item = (u8, f32)> + '_ {
        self.notes[..self.count].iter().rev().copied()
    }
}
