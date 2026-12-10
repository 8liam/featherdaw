//! File analysis, the JSON cache and folder batches.

mod common;

use common::{click_track, kick, noise_burst, write_wav};
use studio_analysis::{AnalysisCache, BatchOutcome, SampleClass, analyze_file, analyze_folder};

#[test]
fn analyze_file_decodes_a_wav() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kick.wav");
    write_wav(&path, &kick(0.5)).unwrap();
    let analysis = analyze_file(&path).unwrap();
    assert_eq!(analysis.class, SampleClass::Kick);
    assert!((analysis.duration_secs - 0.5).abs() < 0.01);
}

#[test]
fn cache_round_trips_and_invalidates_on_change() {
    let audio = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let cache = AnalysisCache::in_dir(store.path()).unwrap();
    let path = audio.path().join("hat.wav");
    write_wav(&path, &noise_burst(0.2, 0.03)).unwrap();

    assert!(cache.get(&path).unwrap().is_none());
    let (fresh, hit) = cache.get_or_analyze(&path).unwrap();
    assert!(!hit);
    let (cached, hit) = cache.get_or_analyze(&path).unwrap();
    assert!(hit);
    assert_eq!(fresh, cached);

    // A different size must miss even if the mtime did not tick.
    write_wav(&path, &noise_burst(0.3, 0.03)).unwrap();
    assert!(cache.get(&path).unwrap().is_none());
}

#[test]
fn silent_file_survives_the_cache() {
    let audio = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let cache = AnalysisCache::in_dir(store.path()).unwrap();
    let path = audio.path().join("silence.wav");
    write_wav(&path, &[0.0; 4410]).unwrap();
    let (fresh, _) = cache.get_or_analyze(&path).unwrap();
    assert_eq!(cache.get(&path).unwrap(), Some(fresh));
}

#[test]
fn folder_batch_skips_cached_files_and_reports_failures() {
    let audio = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let cache = AnalysisCache::in_dir(store.path()).unwrap();
    let nested = audio.path().join("drums");
    std::fs::create_dir(&nested).unwrap();
    write_wav(&nested.join("kick.wav"), &kick(0.4)).unwrap();
    write_wav(&audio.path().join("loop.wav"), &click_track(120.0, 4.0)).unwrap();
    std::fs::write(audio.path().join("broken.wav"), b"not audio").unwrap();
    std::fs::write(audio.path().join("notes.txt"), b"skip me").unwrap();
    std::fs::write(audio.path().join("._kick.wav"), b"apple double").unwrap();
    let residue = audio.path().join("__MACOSX");
    std::fs::create_dir(&residue).unwrap();
    std::fs::write(residue.join("kick.wav"), b"apple double").unwrap();

    let mut seen = Vec::new();
    let first = analyze_folder(&cache, audio.path(), |progress| {
        assert_eq!(
            progress.analysis.is_some(),
            progress.outcome != BatchOutcome::Failed
        );
        seen.push((progress.done, progress.total, progress.outcome));
    })
    .unwrap();
    assert_eq!(first.analyzed, 2);
    assert_eq!(first.cached, 0);
    assert_eq!(first.failed.len(), 1);
    assert_eq!(seen.len(), 3);
    assert!(seen.iter().all(|(_, total, _)| *total == 3));

    let second = analyze_folder(&cache, audio.path(), |progress| {
        assert_ne!(progress.outcome, BatchOutcome::Analyzed);
    })
    .unwrap();
    assert_eq!(second.analyzed, 0);
    assert_eq!(second.cached, 2);
    assert_eq!(second.failed.len(), 1);
}

#[test]
fn missing_folder_is_an_error() {
    let store = tempfile::tempdir().unwrap();
    let cache = AnalysisCache::in_dir(store.path()).unwrap();
    assert!(analyze_folder(&cache, std::path::Path::new("/no/such/folder"), |_| {}).is_err());
}
