//! Background project file operations.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gpui::{App, Context, Task};
use studio_core::Project;
use studio_project::{ProjectError, load_project, load_settings, save_project, save_settings};

use crate::app_state::AppState;
use crate::error::StateError;
use crate::project_store::ProjectStore;
use crate::project_store::config::MISSING_SAMPLES_HINT;
use crate::types::ProjectEvent;

// Recent files use a read-modify-write cycle on the background executor.
static RECENT_FILES: Mutex<()> = Mutex::new(());

impl ProjectStore {
    /// Saves to `path`, or to the current file when `None`.
    pub fn save(
        &mut self,
        path: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), StateError>> {
        let Some(path) = path.or_else(|| self.path.clone()) else {
            return Task::ready(Err(StateError::NoPath));
        };
        let project = self.project.clone();
        let document = self.files.document;
        let revision = self.files.revision;
        self.files.request += 1;
        let request = self.files.request;
        let written = self.files.written.clone();
        let io = cx.background_executor().spawn(async move {
            let path =
                std::path::absolute(&path).map_err(|source| ProjectError::Io { path, source })?;
            // Keep the sequence by destination so an older snapshot cannot overwrite a newer save.
            let mut written = written
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let key = match (path.parent(), path.file_name()) {
                (Some(parent), Some(name)) => parent
                    .canonicalize()
                    .map_or_else(|_| path.clone(), |dir| dir.join(name)),
                _ => path.clone(),
            };
            if written.get(&key).is_some_and(|&last| last > request) {
                return Err(ProjectError::OperationSuperseded);
            }
            save_project(&project, &path)?;
            written.insert(key, request);
            remember_project(&path);
            Ok(path)
        });
        cx.spawn(async move |this, cx| {
            let path = io.await?;
            this.update(cx, |store, cx| {
                if store.files.document == document && request > store.files.latest_save {
                    store.files.latest_save = request;
                    store.path = Some(path);
                    store.dirty = store.files.revision != revision;
                    if store.dirty {
                        // The file holds a state no undo depth is known to match.
                        store.history.forget_clean();
                    } else {
                        store.history.mark_clean();
                        // Later controller moves start a new undo step, so
                        // the saved depth keeps matching the file.
                        store.controller_burst = None;
                    }
                    cx.emit(ProjectEvent::Saved);
                    cx.notify();
                }
            })
            .map_err(|_| ProjectError::OperationSuperseded)?;
            Ok(())
        })
    }

    /// Replaces the project with the one at `path`.
    pub fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) -> Task<Result<(), StateError>> {
        self.files.request += 1;
        let request = self.files.request;
        self.files.latest_open = request;
        let revision = self.files.revision;
        let roots: Vec<_> = cx
            .try_global::<AppState>()
            .map(|app| {
                app.library
                    .read(cx)
                    .folders()
                    .iter()
                    .map(|folder| folder.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        let io = cx.background_executor().spawn(async move {
            let path =
                std::path::absolute(&path).map_err(|source| ProjectError::Io { path, source })?;
            let mut loaded = load_project(&path)?;
            if !loaded.missing_samples.is_empty() && !roots.is_empty() {
                loaded.resolve_samples(&path, &roots)?;
            }
            remember_project(&path);
            Ok::<_, ProjectError>((path, loaded))
        });

        cx.spawn(async move |this, cx| {
            let (path, loaded) = io.await?;
            this.update(cx, |store, cx| {
                if store.files.latest_open != request || store.files.revision != revision {
                    return Err(ProjectError::OperationSuperseded);
                }
                let missing = loaded.missing_samples.len();
                store.project = loaded.project;
                store.history = Default::default();
                store.dirty = false;
                store.path = Some(path);
                store.files.document += 1;
                if missing > 0 {
                    set_hint(format!("{MISSING_SAMPLES_HINT}: {missing}"), cx);
                } else {
                    set_hint(String::new(), cx);
                }
                cx.emit(ProjectEvent::Loaded);
                cx.notify();
                Ok(())
            })
            .map_err(|_| ProjectError::OperationSuperseded)??;
            Ok(())
        })
    }
}

impl ProjectStore {
    /// Replaces the project with `project`, which has no file yet, as New
    /// from template does. History and unsaved changes are dropped, and a
    /// pending open is superseded.
    pub fn open_untitled(&mut self, project: Project, cx: &mut Context<Self>) {
        self.files.request += 1;
        self.files.latest_open = self.files.request;
        self.project = project;
        self.history = Default::default();
        self.dirty = false;
        self.path = None;
        self.files.document += 1;
        set_hint(String::new(), cx);
        cx.emit(ProjectEvent::Loaded);
        cx.notify();
    }
}

pub(super) fn set_hint(text: String, cx: &mut App) {
    if let Some(workspace) = cx.try_global::<AppState>().map(|app| app.workspace.clone()) {
        workspace.update(cx, |workspace, cx| workspace.set_hint(text, cx));
    }
}

fn remember_project(path: &Path) {
    let _guard = RECENT_FILES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let result = load_settings().and_then(|mut settings| {
        settings.remember_project(path.to_path_buf());
        save_settings(&settings)
    });
    if let Err(error) = result {
        tracing::warn!(%error, path = %path.display(), "unable to update recent project files");
    }
}

#[cfg(test)]
mod tests;
