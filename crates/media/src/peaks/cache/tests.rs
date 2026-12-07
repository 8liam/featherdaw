use std::path::{Path, PathBuf};

use studio_core::SampleBuffer;

use super::PeakCache;
use crate::peaks::compute::compute_peaks;

fn buffer(frames: usize, level: f32) -> SampleBuffer {
    SampleBuffer {
        sample_rate: 48_000,
        channels: 1,
        frames,
        data: vec![level; frames].into_boxed_slice(),
    }
}

fn fixture() -> (tempfile::TempDir, PeakCache, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.wav");
    std::fs::write(&source, b"stand-in").unwrap();
    let cache = PeakCache::in_dir(dir.path().join("peaks")).unwrap();
    (dir, cache, source)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir.join("peaks"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn second_lookup_reads_the_file() {
    let (dir, cache, source) = fixture();
    let first = cache.get_or_compute(&source, &buffer(1000, 0.5)).unwrap();
    assert_eq!(files(dir.path()).len(), 1);
    // Different content, same length: only a cache read returns the old peaks.
    let second = cache.get_or_compute(&source, &buffer(1000, 0.1)).unwrap();
    assert_eq!(first, second);
}

#[test]
fn a_different_length_is_recomputed() {
    let (_dir, cache, source) = fixture();
    cache.get_or_compute(&source, &buffer(1000, 0.5)).unwrap();
    let longer = buffer(2000, 0.5);
    let peaks = cache.get_or_compute(&source, &longer).unwrap();
    assert_eq!(peaks, compute_peaks(&longer));
}

#[test]
fn a_corrupt_file_is_replaced() {
    let (dir, cache, source) = fixture();
    let audio = buffer(1000, 0.5);
    cache.get_or_compute(&source, &audio).unwrap();
    let file = files(dir.path()).remove(0);
    std::fs::write(&file, [0xff_u8; 5]).unwrap();
    let peaks = cache.get_or_compute(&source, &audio).unwrap();
    assert_eq!(peaks, compute_peaks(&audio));
    let stored = std::fs::read(&file).unwrap();
    assert_eq!(postcard::to_stdvec(&peaks).unwrap(), stored);
    assert_eq!(files(dir.path()).len(), 1, "temp files left behind");
}

#[test]
fn a_changed_source_gets_a_new_key() {
    let (dir, cache, source) = fixture();
    cache.get_or_compute(&source, &buffer(1000, 0.5)).unwrap();
    std::fs::write(&source, b"a longer stand-in").unwrap();
    cache.get_or_compute(&source, &buffer(1000, 0.5)).unwrap();
    assert_eq!(files(dir.path()).len(), 2);
}
