use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::types::{ExpandedSet, LibraryConfig, LibraryIndex, SearchQuery};

fn folder(path: &Path) -> LibraryFolder {
    let mut config = LibraryConfig::default();
    config.add_folder(path).unwrap();
    config.folders.remove(0)
}

#[test]
fn scan_filters_and_prunes() {
    let dir = tempfile::tempdir().unwrap();
    for path in ["used/kit", "used/empty", "dead", ".hidden"] {
        fs::create_dir_all(dir.path().join(path)).unwrap();
    }
    for path in [
        "used/kit/Kick.WaV",
        "used/kit/Snare.aif",
        "used/hit.aiff",
        "used/loop.FLAC",
        "voice.mp3",
        "mix.ogg",
        "stem.wave",
        "dead/info.txt",
        "used/.hidden.wav",
        ".hidden/other.wav",
    ] {
        fs::write(dir.path().join(path), []).unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("used"), dir.path().join("linked")).unwrap();

    let mut entries = Vec::new();
    let summary = scan_folder(&folder(dir.path()), &mut |batch| {
        entries.extend(batch.entries)
    })
    .unwrap();
    assert_eq!(
        summary,
        ScanSummary {
            folders: 3,
            files: 7,
            errors: 0
        }
    );
    assert_eq!(entries.len(), 10);
    assert!(
        entries
            .iter()
            .all(|entry| !["empty", "dead", "linked"].contains(&entry.name.as_str()))
    );
    for (position, entry) in entries.iter().enumerate() {
        if let Some(parent) = entry.parent {
            assert!(entries[..position].iter().any(|entry| entry.id == parent));
        }
    }
}

#[test]
fn scan_prunes_a_root_with_no_audio() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("notes.txt"), []).unwrap();
    let mut batches = Vec::new();
    let summary = scan_folder(&folder(dir.path()), &mut |batch| batches.push(batch)).unwrap();
    assert_eq!(summary, ScanSummary::default());
    assert!(batches.is_empty());
}

#[test]
fn sorts_and_flattens_expanded_folders() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("Z Kits")).unwrap();
    for path in ["Z Kits/Hat.wav", "kick 10.wav", "KICK 2.wav", "Kick 1.wav"] {
        fs::write(dir.path().join(path), []).unwrap();
    }
    let mut index = LibraryIndex::default();
    scan_folder(&folder(dir.path()), &mut |batch| index.apply_batch(batch)).unwrap();
    let names = |open| {
        index
            .visible_rows(&open, None)
            .into_iter()
            .skip(1)
            .map(|row| (index.entry(row.entry).unwrap().name.as_str(), row.depth))
            .collect::<Vec<_>>()
    };
    assert!(names(ExpandedSet::new()).is_empty());
    let root = index.visible_rows(&ExpandedSet::new(), None)[0].entry;
    let folder = index.visible_rows(&ExpandedSet::from([root]), None)[1].entry;
    assert_eq!(
        names(ExpandedSet::from([root, folder])),
        [
            ("Z Kits", 1),
            ("Hat.wav", 2),
            ("Kick 1.wav", 1),
            ("KICK 2.wav", 1),
            ("kick 10.wav", 1),
        ]
    );
}

fn audio(id: u32, name: String) -> LibraryEntry {
    LibraryEntry {
        id: EntryId(id),
        parent: None,
        path: name.clone().into(),
        name,
        kind: EntryKind::Audio(crate::AudioFormat::Wav),
    }
}

#[test]
fn search_ranks_prefixes_and_matches_all_words() {
    let names = [
        "processed KICK soft.wav",
        "KICK Soft 2.wav",
        "Soft hat.wav",
        "Soft kick.wav",
    ];
    let mut index = LibraryIndex::default();
    index.apply_batch(ScanBatch {
        folder: Default::default(),
        entries: names
            .into_iter()
            .enumerate()
            .map(|(id, name)| audio(id as u32, name.into()))
            .collect(),
    });
    let query = SearchQuery {
        text: "  KiCk Soft ".into(),
    };
    assert_eq!(index.search(&query, 2), [EntryId(1), EntryId(0)]);
    assert_eq!(
        index.search(&query, 10),
        [EntryId(1), EntryId(0), EntryId(3)]
    );
}

/// Search budget for 100,000 entries in an optimised build.
const SEARCH_BUDGET_RELEASE: Duration = Duration::from_millis(20);
/// Debug builds run several times slower and share the machine with other
/// builds, so they get a looser budget that still catches a linear-scan
/// regression.
const SEARCH_BUDGET_DEBUG: Duration = Duration::from_millis(250);

#[test]
fn search_100k_under_20_ms() {
    let mut index = LibraryIndex::default();
    index.apply_batch(ScanBatch {
        folder: Default::default(),
        entries: (0..100_000)
            .map(|id| audio(id, format!("sample {id} Kick.wav")))
            .collect(),
    });
    let start = Instant::now();
    let found = index.search(
        &SearchQuery {
            text: "kick 99999".into(),
        },
        100,
    );
    let elapsed = start.elapsed();
    eprintln!("100,000-entry search: {elapsed:?}");
    assert_eq!(found, [EntryId(99_999)]);
    let budget = if cfg!(debug_assertions) {
        SEARCH_BUDGET_DEBUG
    } else {
        SEARCH_BUDGET_RELEASE
    };
    assert!(elapsed < budget, "{elapsed:?} over {budget:?}");
}

#[test]
#[ignore = "generates 50,000 files in the temp directory"]
fn scan_large() {
    let fixture = tempfile::tempdir().unwrap();
    for directory in 0..100 {
        let subdir = fixture.path().join(format!("kit {directory}"));
        fs::create_dir(&subdir).unwrap();
        for file in 0..500 {
            fs::write(subdir.join(format!("sample {file}.wav")), []).unwrap();
        }
    }
    let root = folder(fixture.path());
    let start = Instant::now();
    let mut first = None;
    let mut entries = 0;
    let mut index = LibraryIndex::default();
    let mut max_merge = Duration::ZERO;
    let summary = scan_folder(&root, &mut |batch| {
        first.get_or_insert_with(|| start.elapsed());
        assert!(batch.entries.len() <= SCAN_BATCH_SIZE);
        entries += batch.entries.len();
        let merge = Instant::now();
        index.apply_batch(batch);
        max_merge = max_merge.max(merge.elapsed());
    })
    .unwrap();
    let elapsed = start.elapsed();
    let first = first.unwrap();
    eprintln!(
        "50,000-file scan: first batch {first:?}, scan and index {elapsed:?}, slowest batch merge {max_merge:?}"
    );
    assert_eq!(summary.files, 50_000);
    assert_eq!(entries, 50_101);
    assert!(first < Duration::from_millis(200), "{first:?}");
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
}

#[test]
fn scan_lists_feather_and_fl_projects() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Song.osp", "Old.FLP", "notes.txt"] {
        fs::write(dir.path().join(name), []).unwrap();
    }
    let mut entries = Vec::new();
    scan_folder(&folder(dir.path()), &mut |batch| {
        entries.extend(batch.entries)
    })
    .unwrap();
    let mut projects: Vec<_> = entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Project)
        .map(|entry| entry.name.as_str())
        .collect();
    projects.sort_unstable();
    assert_eq!(projects, ["Old.FLP", "Song.osp"]);
}
