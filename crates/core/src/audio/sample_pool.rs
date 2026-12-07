//! Decoded samples by id.

use std::sync::Arc;

use crate::ids::SampleId;

use super::types::{SampleBuffer, SamplePool};

impl SamplePool {
    /// An empty pool.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a buffer and returns the one it replaced.
    pub fn insert(&mut self, id: SampleId, buffer: Arc<SampleBuffer>) -> Option<Arc<SampleBuffer>> {
        self.buffers.insert(id, buffer)
    }

    /// The buffer for `id`, if loaded.
    pub fn get(&self, id: SampleId) -> Option<&Arc<SampleBuffer>> {
        self.buffers.get(&id)
    }

    /// Removes and returns a buffer.
    pub fn remove(&mut self, id: SampleId) -> Option<Arc<SampleBuffer>> {
        self.buffers.remove(&id)
    }

    /// Number of loaded samples.
    pub fn len(&self) -> usize {
        self.buffers.len()
    }

    /// Whether nothing is loaded.
    pub fn is_empty(&self) -> bool {
        self.buffers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_get_remove() {
        let mut pool = SamplePool::new();
        assert!(pool.is_empty());
        let buffer = Arc::new(SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames: 2,
            data: vec![0.0, 1.0].into_boxed_slice(),
        });
        assert!(pool.insert(SampleId(1), buffer.clone()).is_none());
        assert_eq!(pool.len(), 1);
        assert_eq!(pool.get(SampleId(1)), Some(&buffer));
        assert_eq!(pool.remove(SampleId(1)), Some(buffer));
        assert!(pool.get(SampleId(1)).is_none());
    }
}
