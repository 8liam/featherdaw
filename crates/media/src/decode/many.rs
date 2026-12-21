//! Decoding several files at once.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::SampleBuffer;

use super::decoder::decode_file;
use crate::error::MediaError;

/// Decodes every file in `paths` at `target_sample_rate`, spread over the
/// machine's cores. Results come back in the order of `paths`.
pub fn decode_files(
    paths: &[&Path],
    target_sample_rate: u32,
) -> Vec<Result<SampleBuffer, MediaError>> {
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(paths.len());
    if workers <= 1 {
        return paths
            .iter()
            .map(|path| decode_file(path, target_sample_rate))
            .collect();
    }
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Result<SampleBuffer, MediaError>>>> =
        Mutex::new(std::iter::repeat_with(|| None).take(paths.len()).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(path) = paths.get(index) else {
                        break;
                    };
                    let decoded = decode_file(path, target_sample_rate);
                    results
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)[index] = Some(decoded);
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .into_iter()
        .zip(paths)
        // Every index was taken by a worker, and a worker that panics
        // takes the scope down with it, so each slot is filled.
        .map(|(result, path)| result.unwrap_or_else(|| decode_file(path, target_sample_rate)))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn keeps_the_order_of_the_paths_and_reports_each_failure() {
        let dir = tempfile::tempdir().unwrap();
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 8_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut paths = Vec::new();
        for frames in [10usize, 20, 30, 40] {
            let path = dir.path().join(format!("{frames}.wav"));
            let mut writer = hound::WavWriter::create(&path, spec).unwrap();
            for _ in 0..frames {
                writer.write_sample(0i16).unwrap();
            }
            writer.finalize().unwrap();
            paths.push(path);
        }
        paths.insert(2, dir.path().join("missing.wav"));
        let borrowed: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
        let decoded = decode_files(&borrowed, 0);
        let frames: Vec<Option<usize>> = decoded
            .iter()
            .map(|result| result.as_ref().ok().map(|buffer| buffer.frames))
            .collect();
        assert_eq!(frames, [Some(10), Some(20), None, Some(30), Some(40)]);
        for (path, result) in borrowed.iter().zip(&decoded) {
            let alone = decode_file(path, 0);
            assert_eq!(alone.is_ok(), result.is_ok());
            if let (Ok(alone), Ok(result)) = (alone, result) {
                assert_eq!(&alone, result);
            }
        }
    }
}
