//! Stretched, pitched and reversed clip audio, kept between compiles so an
//! edit does not stretch every clip again. Holding the buffers here also means the
//! audio thread never drops the last reference to one.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use studio_core::{STRETCH_UNITY_PPM, SampleBuffer, SampleId};

use crate::config::STRETCH_CACHE_ENTRIES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    sample: SampleId,
    sample_rate: u32,
    frames: usize,
    ratio_ppm: u32,
    reverse: bool,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<Key, (Arc<SampleBuffer>, u64)>,
    clock: u64,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);

fn lock() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A clip buffer the cache does not hold yet. `run` makes it, so the next
/// compile finds it ready. Safe to run on any thread.
#[derive(Debug, Clone)]
pub struct PendingStretch {
    sample: SampleId,
    buffer: Arc<SampleBuffer>,
    ratio_ppm: u32,
    reverse: bool,
}

impl PendingStretch {
    /// Stretches the buffer into the cache.
    pub fn run(self) {
        drop(stretched(
            self.sample,
            &self.buffer,
            self.ratio_ppm,
            self.reverse,
        ));
    }
}

/// The buffer `stretched` would make, when the cache does not hold it.
pub(crate) fn pending(
    sample: SampleId,
    buffer: &Arc<SampleBuffer>,
    ratio_ppm: u32,
    reverse: bool,
) -> Option<PendingStretch> {
    let key = Key {
        sample,
        sample_rate: buffer.sample_rate,
        frames: buffer.frames,
        ratio_ppm,
        reverse,
    };
    (!lock().entries.contains_key(&key)).then(|| PendingStretch {
        sample,
        buffer: Arc::clone(buffer),
        ratio_ppm,
        reverse,
    })
}

/// Whether `count` new buffers fit the cache without evicting each other.
pub(crate) fn fits(count: usize) -> bool {
    count <= STRETCH_CACHE_ENTRIES
}

/// `buffer` of `sample` stretched to `ratio_ppm / 1_000_000` of its length,
/// then played backwards when `reverse` is set.
pub(crate) fn stretched(
    sample: SampleId,
    buffer: &SampleBuffer,
    ratio_ppm: u32,
    reverse: bool,
) -> Arc<SampleBuffer> {
    let key = Key {
        sample,
        sample_rate: buffer.sample_rate,
        frames: buffer.frames,
        ratio_ppm,
        reverse,
    };
    {
        let mut cache = lock();
        cache.clock += 1;
        let clock = cache.clock;
        if let Some((found, used)) = cache.entries.get_mut(&key) {
            *used = clock;
            return Arc::clone(found);
        }
    }
    // Stretch unlocked, so a render on another thread does not hold up the
    // UI. Two threads may stretch the same buffer once each; the last wins.
    let mut made = if ratio_ppm == STRETCH_UNITY_PPM {
        buffer.clone()
    } else {
        let ratio = f64::from(ratio_ppm) / f64::from(STRETCH_UNITY_PPM);
        studio_media::time_stretch(buffer, ratio)
    };
    if reverse {
        reversed(&mut made);
    }
    let made = Arc::new(made);
    let mut cache = lock();
    cache.clock += 1;
    let clock = cache.clock;
    if cache.entries.len() >= STRETCH_CACHE_ENTRIES
        && let Some(oldest) = cache
            .entries
            .iter()
            .min_by_key(|(_, (_, used))| *used)
            .map(|(key, _)| *key)
    {
        cache.entries.remove(&oldest);
    }
    cache.entries.insert(key, (Arc::clone(&made), clock));
    made
}

/// Turns `buffer` around in place, one channel at a time.
fn reversed(buffer: &mut SampleBuffer) {
    if buffer.frames == 0 {
        return;
    }
    for channel in buffer.data.chunks_exact_mut(buffer.frames) {
        channel.reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversing_twice_gives_the_sample_back() {
        let frames = 1_001;
        let sample = SampleBuffer {
            sample_rate: 48_000,
            channels: 2,
            frames,
            data: (0..frames * 2).map(|index| index as f32).collect(),
        };
        let backwards = stretched(SampleId(90_001), &sample, STRETCH_UNITY_PPM, true);
        assert_eq!(backwards.data[0], (frames - 1) as f32);
        assert_eq!(backwards.data[frames], (frames * 2 - 1) as f32);
        let again = stretched(SampleId(90_002), &backwards, STRETCH_UNITY_PPM, true);
        assert_eq!(*again.data, *sample.data);
    }
}
