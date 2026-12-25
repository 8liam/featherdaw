//! Stretched, pitched and reversed clip audio, kept between compiles so an
//! edit does not stretch every clip again. Holding the buffers here also means the
//! audio thread never drops the last reference to one.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher as _};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

use studio_core::{STRETCH_UNITY_PPM, SampleBuffer, SampleId};
use studio_utils::parallel;

use crate::config::STRETCH_CACHE_IDLE_ENTRIES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    sample: SampleId,
    sample_rate: u32,
    frames: usize,
    ratio_ppm: u32,
    reverse: bool,
}

struct Entry {
    made: Arc<SampleBuffer>,
    /// The audio `made` came from. Kept as a pointer, so an entry that still
    /// fits its sample is found without reading the audio.
    source: Weak<SampleBuffer>,
    /// Hash of that audio, for the same file decoded again.
    content: u64,
    used: u64,
}

impl Entry {
    fn is_from(&self, source: &Arc<SampleBuffer>) -> bool {
        std::ptr::eq(self.source.as_ptr(), Arc::as_ptr(source))
    }

    /// Whether only the cache holds the buffer. A song or a pending compile
    /// that plays it holds it too, so dropping it then would free nothing.
    fn is_idle(&self) -> bool {
        Arc::strong_count(&self.made) == 1
    }
}

#[derive(Default)]
struct Cache {
    entries: HashMap<Key, Entry>,
    clock: u64,
}

impl Cache {
    /// Marks an entry as used last and returns its buffer.
    fn touch(&mut self, key: &Key, fits: impl FnOnce(&Entry) -> bool) -> Option<Arc<SampleBuffer>> {
        self.clock += 1;
        let entry = self.entries.get_mut(key).filter(|entry| fits(entry))?;
        entry.used = self.clock;
        Some(Arc::clone(&entry.made))
    }

    /// Drops the idle buffers used longest ago until the limit is met.
    fn trim(&mut self) {
        let mut idle: Vec<(u64, Key)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.is_idle())
            .map(|(key, entry)| (entry.used, *key))
            .collect();
        let excess = idle.len().saturating_sub(STRETCH_CACHE_IDLE_ENTRIES);
        if excess == 0 {
            return;
        }
        idle.sort_unstable_by_key(|(used, _)| *used);
        for (_, key) in idle.into_iter().take(excess) {
            self.entries.remove(&key);
        }
    }
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);

fn lock() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn key(sample: SampleId, buffer: &SampleBuffer, ratio_ppm: u32, reverse: bool) -> Key {
    Key {
        sample,
        sample_rate: buffer.sample_rate,
        frames: buffer.frames,
        ratio_ppm,
        reverse,
    }
}

fn content_hash(buffer: &SampleBuffer) -> u64 {
    let mut hasher = DefaultHasher::new();
    for sample in &buffer.data {
        hasher.write_u32(sample.to_bits());
    }
    hasher.finish()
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
    /// Stretches the buffer into the cache. Hold the result until the song
    /// that needs it is compiled, since the cache may drop what nobody holds.
    pub fn run(self) -> Arc<SampleBuffer> {
        stretched(self.sample, &self.buffer, self.ratio_ppm, self.reverse)
    }
}

/// Runs every stretch, several at once. Hold the results as for `run`.
pub fn run_stretches(pending: &[PendingStretch]) -> Vec<Arc<SampleBuffer>> {
    parallel::map(pending, parallel::all_cores(), |stretch| {
        stretch.clone().run()
    })
}

/// The buffer `stretched` would make, when the cache does not hold it.
pub(crate) fn pending(
    sample: SampleId,
    buffer: &Arc<SampleBuffer>,
    ratio_ppm: u32,
    reverse: bool,
) -> Option<PendingStretch> {
    let key = key(sample, buffer, ratio_ppm, reverse);
    // Audio decoded again counts as missing: `run` then compares it, which
    // is too slow for the UI thread.
    let ready = lock()
        .entries
        .get(&key)
        .is_some_and(|entry| entry.is_from(buffer));
    (!ready).then(|| PendingStretch {
        sample,
        buffer: Arc::clone(buffer),
        ratio_ppm,
        reverse,
    })
}

/// Drops buffers no song plays any more, beyond the few kept for undo.
pub(crate) fn trim() {
    lock().trim();
}

/// `buffer` of `sample` stretched to `ratio_ppm / 1_000_000` of its length,
/// then played backwards when `reverse` is set.
pub(crate) fn stretched(
    sample: SampleId,
    buffer: &Arc<SampleBuffer>,
    ratio_ppm: u32,
    reverse: bool,
) -> Arc<SampleBuffer> {
    let key = key(sample, buffer, ratio_ppm, reverse);
    if let Some(found) = lock().touch(&key, |entry| entry.is_from(buffer)) {
        return found;
    }
    // The file may have been decoded again, or replaced by another take.
    let content = content_hash(buffer);
    {
        let mut cache = lock();
        if let Some(found) = cache.touch(&key, |entry| entry.content == content) {
            if let Some(entry) = cache.entries.get_mut(&key) {
                entry.source = Arc::downgrade(buffer);
            }
            return found;
        }
    }
    // Stretch unlocked, so a render on another thread does not hold up the
    // UI. Two threads may stretch the same buffer once each; the last wins.
    let mut made = if ratio_ppm == STRETCH_UNITY_PPM {
        SampleBuffer::clone(buffer)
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
    let entry = Entry {
        made: Arc::clone(&made),
        source: Arc::downgrade(buffer),
        content,
        used: cache.clock,
    };
    cache.entries.insert(key, entry);
    cache.trim();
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

    const RATE: u32 = 48_000;
    const HALF_PPM: u32 = STRETCH_UNITY_PPM / 2;

    fn sample(frames: usize, offset: f32) -> Arc<SampleBuffer> {
        Arc::new(SampleBuffer {
            sample_rate: RATE,
            channels: 2,
            frames,
            data: (0..frames * 2).map(|index| index as f32 + offset).collect(),
        })
    }

    /// Whether the cache has the buffer of `id` at half length.
    fn cached(id: u64, buffer: &Arc<SampleBuffer>) -> bool {
        pending(SampleId(id), buffer, HALF_PPM, false).is_none()
    }

    #[test]
    fn reversing_twice_gives_the_sample_back() {
        let frames = 1_001;
        let sample = sample(frames, 0.0);
        let backwards = stretched(SampleId(90_001), &sample, STRETCH_UNITY_PPM, true);
        assert_eq!(backwards.data[0], (frames - 1) as f32);
        assert_eq!(backwards.data[frames], (frames * 2 - 1) as f32);
        let again = stretched(SampleId(90_002), &backwards, STRETCH_UNITY_PPM, true);
        assert_eq!(*again.data, *sample.data);
    }

    #[test]
    fn buffers_in_use_stay_and_idle_ones_are_limited() {
        let mut cache = Cache::default();
        let source = sample(1, 0.0);
        let count = STRETCH_CACHE_IDLE_ENTRIES as u64 * 2;
        let made: Vec<_> = (0..count)
            .map(|id| {
                let made = sample(1, id as f32);
                let entry = Entry {
                    made: Arc::clone(&made),
                    source: Arc::downgrade(&source),
                    content: 0,
                    used: id,
                };
                cache
                    .entries
                    .insert(key(SampleId(id), &source, HALF_PPM, false), entry);
                made
            })
            .collect();
        cache.trim();
        assert_eq!(cache.entries.len(), made.len());

        drop(made);
        cache.trim();
        assert_eq!(cache.entries.len(), STRETCH_CACHE_IDLE_ENTRIES);
        // The ones used last are kept.
        let first_kept = count - STRETCH_CACHE_IDLE_ENTRIES as u64;
        assert!(cache.entries.keys().all(|key| key.sample.0 >= first_kept));
    }

    #[test]
    fn replaced_audio_of_the_same_length_is_stretched_again() {
        let id = 90_003;
        let first = sample(4_000, 0.0);
        let held = stretched(SampleId(id), &first, HALF_PPM, false);
        assert!(cached(id, &first));

        // The same audio decoded again keeps its buffer.
        let again = sample(4_000, 0.0);
        assert!(!cached(id, &again));
        let reused = stretched(SampleId(id), &again, HALF_PPM, false);
        assert!(Arc::ptr_eq(&held, &reused));
        assert!(cached(id, &again));

        let edited = sample(4_000, 0.5);
        let made = stretched(SampleId(id), &edited, HALF_PPM, false);
        assert_eq!(*made, studio_media::time_stretch(&edited, 0.5));
        assert_ne!(made, held);
    }
}
