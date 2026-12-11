//! Stretched and pitched clip audio, kept between compiles so an edit does
//! not stretch every clip again. Holding the buffers here also means the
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
}

#[derive(Default)]
struct Cache {
    entries: HashMap<Key, (Arc<SampleBuffer>, u64)>,
    clock: u64,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);

/// `buffer` of `sample` stretched to `ratio_ppm / 1_000_000` of its length.
pub(crate) fn stretched(
    sample: SampleId,
    buffer: &SampleBuffer,
    ratio_ppm: u32,
) -> Arc<SampleBuffer> {
    let key = Key {
        sample,
        sample_rate: buffer.sample_rate,
        frames: buffer.frames,
        ratio_ppm,
    };
    let lock = || CACHE.lock().unwrap_or_else(PoisonError::into_inner);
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
    let ratio = f64::from(ratio_ppm) / f64::from(STRETCH_UNITY_PPM);
    let made = Arc::new(studio_media::time_stretch(buffer, ratio));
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
