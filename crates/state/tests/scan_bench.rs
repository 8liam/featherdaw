//! Wall-clock scan timing in a headless app with real timers.
//!
//! Runs on the main thread, as the macOS platform requires, so it has its
//! own `main` and does nothing unless `--ignored` is passed:
//! `cargo test -p studio-state --release --test scan_bench -- --ignored`.
//! Under `--list`, which nextest passes to find tests, it reports none.

#![allow(clippy::panic, reason = "a timing harness aborts when its setup fails")]

use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::AppContext as _;

use studio_state::{LibraryStore, ScanProgress};

/// Audio files per run.
const FILES: [usize; 2] = [20_000, 80_000];
const FILES_PER_FOLDER: usize = 200;
const POLL: Duration = Duration::from_millis(1);

fn make_library(root: &Path, files: usize) {
    for index in 0..files {
        let folder = root.join(format!("pack-{}", index / FILES_PER_FOLDER));
        if index % FILES_PER_FOLDER == 0 {
            fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{error}"));
        }
        fs::write(folder.join(format!("hit-{index}.wav")), [])
            .unwrap_or_else(|error| panic!("{error}"));
    }
}

fn main() {
    let has = |flag: &str| std::env::args().any(|arg| arg == flag);
    if has("--list") || !has("--ignored") {
        return;
    }
    studio_utils::paths::isolate_config_dir();
    let roots: Vec<_> = FILES
        .iter()
        .map(|files| {
            let dir = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
            make_library(dir.path(), *files);
            (*files, dir)
        })
        .collect();
    gpui::platform::headless().run(move |cx| {
        cx.spawn(async move |cx| {
            for (files, dir) in &roots {
                let notifies = Rc::new(Cell::new(0_usize));
                let store = cx.new(LibraryStore::new);
                let counter = notifies.clone();
                let _observe =
                    cx.update(|cx| cx.observe(&store, move |_, _| counter.set(counter.get() + 1)));
                let start = Instant::now();
                store.update(cx, |store, cx| {
                    store
                        .add_folder(dir.path().to_path_buf(), cx)
                        .unwrap_or_else(|error| panic!("{error}"));
                });
                loop {
                    cx.background_executor().timer(POLL).await;
                    let done =
                        store.read_with(cx, |store, _| store.scan_progress() == ScanProgress::Idle);
                    if done {
                        break;
                    }
                }
                let elapsed = start.elapsed();
                let last = dir
                    .path()
                    .join(format!("pack-{}", (files - 1) / FILES_PER_FOLDER))
                    .join(format!("hit-{}.wav", files - 1));
                let complete = store.read_with(cx, |store, _| {
                    store
                        .index()
                        .find_path(&last.canonicalize().unwrap_or(last.clone()))
                        .is_some()
                        || store.index().find_path(&last).is_some()
                });
                println!(
                    "scan: files={files} complete={complete} ms={} notifies={}",
                    elapsed.as_millis(),
                    notifies.get()
                );
                assert!(complete, "scan of {files} files missed the last file");
                store.update(cx, |store, cx| {
                    for id in store.folders().iter().map(|f| f.id).collect::<Vec<_>>() {
                        store.remove_folder(id, cx);
                    }
                });
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
