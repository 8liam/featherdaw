//! Creates the stores and registers them as a gpui global.

use gpui::{App, AppContext as _, Entity, Global};
use studio_core::EngineControl;

use crate::engine_bridge::EngineBridge;
use crate::library_store::LibraryStore;
use crate::project_store::ProjectStore;
use crate::sample_store::SampleStore;
use crate::workspace_state::WorkspaceState;

/// Handles to every store.
pub struct AppState {
    /// The open project.
    pub project: Entity<ProjectStore>,
    /// Selection and modes.
    pub workspace: Entity<WorkspaceState>,
    /// Library folders and index.
    pub library: Entity<LibraryStore>,
    /// Decoded samples.
    pub samples: Entity<SampleStore>,
    /// Link to the audio engine.
    pub engine: Entity<EngineBridge>,
}

impl Global for AppState {}

impl AppState {
    /// Creates every store. `None` runs without audio.
    pub fn init(cx: &mut App, engine: Option<Box<dyn EngineControl>>) {
        let project = cx.new(ProjectStore::new);
        let workspace = cx.new(|cx| WorkspaceState::new(&project, cx));
        let library = cx.new(LibraryStore::new);
        let engine = cx.new(|cx| EngineBridge::new(engine, &project, &workspace, cx));
        let samples = cx.new(|cx| SampleStore::new(&project, &engine, cx));
        cx.set_global(Self {
            project,
            workspace,
            library,
            samples,
            engine,
        });
    }

    /// State without an audio engine, for examples and tests.
    pub fn init_demo(cx: &mut App) {
        Self::init(cx, None);
    }

    /// The registered state. `init` must have run.
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}
