//! Slot lookups.

use studio_core::ProcessorKey;

use super::types::ProcessorSlots;

impl ProcessorSlots {
    /// The engine slot of a processor's owner.
    pub fn get(&self, key: ProcessorKey) -> Option<u32> {
        self.slots.get(&key).copied()
    }

    /// Number of processors with a slot.
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether no processor has a slot.
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}
