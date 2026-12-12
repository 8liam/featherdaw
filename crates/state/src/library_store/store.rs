//! Folder management and scanning.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};

use gpui::{Context, SharedString};
use studio_library::{
    EntryKind, LibraryConfig, LibraryError, LibraryFolder, LibraryFolderId, LibraryIndex,
    ScanBatch, load_config, packs, presets, save_config, scan_folder,
};

use super::config::{
    PACKS_ROOT, PRESETS_ROOT, SCAN_MESSAGES_PER_UPDATE, SCAN_QUEUE_SIZE, SCAN_UPDATE_INTERVAL,
    USER_PRESETS_ROOT,
};
use super::types::{LibraryStore, ScanJob, ScanMessage};
use crate::AppState;
use crate::error::StateError;
use crate::types::ScanProgress;

impl LibraryStore {
    /// Loads the saved folders and starts the scans.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (config, config_error) = match load_config() {
            Ok(config) => (config, None),
            Err(error) => {
                tracing::warn!(%error, "could not load library config");
                (LibraryConfig::default(), Some(error.to_string().into()))
            }
        };
        let mut store = Self {
            config,
            config_error,
            index: LibraryIndex::default(),
            progress: ScanProgress::Idle,
            scan_error: None,
            revision: 0,
            scan: None,
        };
        store.rescan(cx);
        store
    }

    /// User folders in browser order. The built-in Packs root is implicit.
    pub fn folders(&self) -> &[LibraryFolder] {
        &self.config.folders
    }

    /// Adds a folder, persists the list and starts a scan.
    pub fn add_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Result<(), StateError> {
        self.add_folders([path], cx)
    }

    /// Adds valid folders from one import, then saves and scans once.
    pub fn add_folders(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        self.check_config()?;
        let mut next = self.config.clone();
        let mut error = None;
        for path in paths {
            match next.add_folder(&path) {
                Ok(_) => {}
                Err(duplicate @ LibraryError::AlreadyInLibrary(_)) => hint(duplicate, cx),
                Err(rejected) => {
                    error.get_or_insert(rejected);
                }
            }
        }
        if next != self.config {
            self.save(next, cx)?;
        }
        error.map_or(Ok(()), |error| Err(error.into()))
    }

    /// Removes a folder from the browser.
    pub fn remove_folder(&mut self, id: LibraryFolderId, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        next.folders.retain(|folder| folder.id != id);
        if next != self.config
            && let Err(error) = self.save(next, cx)
        {
            hint(error, cx);
        }
    }

    /// Cancels an older scan, rebuilds the index and begins a fresh scan.
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        self.scan = None;
        self.index = LibraryIndex::default();
        self.revision = self.revision.wrapping_add(1);
        self.scan_error = None;
        self.index_packs();
        let folders = self.config.folders.clone();
        for folder in &folders {
            self.index.apply_batch(ScanBatch {
                folder: folder.id,
                entries: vec![folder.root_entry()],
            });
        }
        self.progress = if folders.is_empty() {
            ScanProgress::Idle
        } else {
            self.scan = Some(start_scan(folders, cx));
            ScanProgress::Scanning {
                folders_done: 0,
                folders_total: self.config.folders.len(),
                files_found: 0,
            }
        };
        cx.notify();
    }

    /// Indexes the shipped sample packs and the factory and user presets as
    /// built-in roots, each under the highest free folder id.
    fn index_packs(&mut self) {
        let user_presets = presets::user_root().filter(|path| path.is_dir());
        let roots = [
            (PACKS_ROOT, packs::root()),
            (PRESETS_ROOT, presets::root()),
            (USER_PRESETS_ROOT, user_presets),
        ];
        let mut used = Vec::new();
        for (name, path) in roots {
            let Some(path) = path else {
                continue;
            };
            // The config has at most MAX_LIBRARY_FOLDERS entries.
            let id = (0..=u32::MAX).rev().map(LibraryFolderId).find(|id| {
                self.config.folders.iter().all(|folder| folder.id != *id) && !used.contains(id)
            });
            let Some(id) = id else {
                return;
            };
            used.push(id);
            let folder = LibraryFolder {
                id,
                path,
                display_name: name.into(),
            };
            self.index.apply_batch(ScanBatch {
                folder: id,
                entries: vec![folder.root_entry()],
            });
            // The shipped directories are small. Index them immediately so their
            // sounds can be browsed even while a user folder is still scanning.
            if let Err(error) = scan_folder(&folder, &mut |batch| self.index.apply_batch(batch)) {
                self.scan_error = Some(error.to_string().into());
            }
        }
    }

    /// The scanned entries.
    pub fn index(&self) -> &LibraryIndex {
        &self.index
    }

    /// State of the current scan.
    pub fn scan_progress(&self) -> ScanProgress {
        self.progress
    }

    /// Changes when the scan starts over and entry ids are reset.
    pub fn index_revision(&self) -> u64 {
        self.revision
    }

    /// The most recent configuration or scan error.
    pub fn scan_error(&self) -> Option<&SharedString> {
        self.config_error.as_ref().or(self.scan_error.as_ref())
    }

    fn check_config(&self) -> Result<(), StateError> {
        match &self.config_error {
            Some(message) => Err(LibraryError::ConfigUnavailable(message.to_string()).into()),
            None => Ok(()),
        }
    }

    fn save(&mut self, next: LibraryConfig, cx: &mut Context<Self>) -> Result<(), StateError> {
        self.check_config()?;
        save_config(&next)?;
        self.config = next;
        self.rescan(cx);
        Ok(())
    }

    fn merge(&mut self, message: ScanMessage, cx: &mut Context<Self>) {
        if let ScanProgress::Scanning {
            folders_done,
            folders_total,
            files_found,
        } = &mut self.progress
        {
            match message {
                ScanMessage::Batch(batch) => {
                    *files_found += batch
                        .entries
                        .iter()
                        .filter(|entry| matches!(entry.kind, EntryKind::Audio(_)))
                        .count();
                    self.index.apply_batch(batch);
                }
                ScanMessage::FolderDone(error) => {
                    if let Some(error) = error {
                        self.scan_error = Some(error);
                    }
                    *folders_done += 1;
                    if folders_done == folders_total {
                        self.progress = ScanProgress::Idle;
                    }
                }
            }
            cx.notify();
        }
    }
}

fn start_scan(folders: Vec<LibraryFolder>, cx: &mut Context<LibraryStore>) -> ScanJob {
    let (sender, receiver) = mpsc::sync_channel(SCAN_QUEUE_SIZE);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = cancelled.clone();
    let executor = cx.background_executor().clone();
    executor
        .spawn(async move {
            let cancelled = || worker_cancelled.load(Ordering::Relaxed);
            for folder in folders {
                if cancelled() {
                    break;
                }
                let error = match folder.scan_until(cancelled, |batch| {
                    sender.send(ScanMessage::Batch(batch)).is_ok()
                }) {
                    Ok(Some(_)) => None,
                    Ok(None) => break,
                    Err(error) => Some(error.to_string().into()),
                };
                if sender.send(ScanMessage::FolderDone(error)).is_err() {
                    break;
                }
            }
        })
        .detach();

    let task = cx.spawn(async move |this, cx| {
        loop {
            executor.timer(SCAN_UPDATE_INTERVAL).await;
            // Take everything waiting, up to a cap, so the scan is not held to
            // one batch per update while the UI still updates once per tick.
            let mut messages = Vec::new();
            let mut disconnected = false;
            while messages.len() < SCAN_MESSAGES_PER_UPDATE {
                match receiver.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if !messages.is_empty()
                && this
                    .update(cx, |store, cx| {
                        for message in messages {
                            store.merge(message, cx);
                        }
                    })
                    .is_err()
            {
                break;
            }
            if disconnected {
                break;
            }
        }
    });
    ScanJob {
        cancelled,
        _task: task,
    }
}

fn hint(message: impl std::fmt::Display, cx: &mut Context<LibraryStore>) {
    if let Some(app) = cx.try_global::<AppState>() {
        let workspace = app.workspace.clone();
        workspace.update(cx, |state, cx| state.set_hint(message.to_string(), cx));
    }
}
