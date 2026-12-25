//! The state every tool runs against: backend, library and analysis cache.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use studio_analysis::AnalysisCache;
use studio_control::{
    Library, LibraryQuery, RequestPayload, Response, Session, SessionCommand, query_library,
    socket_path,
};
use studio_core::Project;
use studio_library::LibraryConfig;
use studio_plugin::Registry;

use super::live::LiveClient;
use super::probe::{SocketState, socket_state};
use super::types::{Backend, ConnectionStatus, ModeName};
use crate::error::ToolError;
use crate::paths::check_request;

/// Owned by one worker thread; tools get `&mut Studio`.
#[derive(Default)]
pub struct Studio {
    backend: Option<Backend>,
    library: Option<Library>,
    cache: Option<AnalysisCache>,
}

/// Built-ins plus hosted plugins: every Audio Unit, and the CLAP and VST3
/// plugins in the app's scan cache. Nothing is scanned here, so a plugin the
/// app has not scanned yet is missing. Built once per process.
fn hosted_registry() -> Arc<Registry> {
    static REGISTRY: OnceLock<Arc<Registry>> = OnceLock::new();
    let registry = REGISTRY.get_or_init(|| {
        let catalog = studio_hosting::scan(&studio_hosting::ScanMode::CacheOnly);
        // The app's own default, so a project plays the same way here.
        let by_default =
            studio_project::load_settings().is_ok_and(|settings| settings.sandbox_plugins);
        let sandbox = std::env::current_exe()
            .ok()
            .map(|helper| studio_hosting::Sandbox { helper, by_default });
        Arc::new(studio_hosting::registry_with_plugins(
            &catalog,
            sandbox.as_ref(),
        ))
    });
    Arc::clone(registry)
}

fn new_session() -> Box<Session> {
    Box::new(Session::new(hosted_registry()))
}

fn socket() -> Option<PathBuf> {
    match socket_path() {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::warn!(%error, "no control socket path; headless only");
            None
        }
    }
}

/// Requests a headless session may serve before a project is open again.
fn allowed_without_project(payload: &RequestPayload) -> bool {
    matches!(
        payload,
        RequestPayload::Hello { .. }
            | RequestPayload::Status
            | RequestPayload::Catalog(_)
            | RequestPayload::Library(_)
            | RequestPayload::Live(_)
            | RequestPayload::Session(
                SessionCommand::New { .. }
                    | SessionCommand::Open { .. }
                    | SessionCommand::OpenPackage { .. }
                    | SessionCommand::ImportFlp { .. }
                    | SessionCommand::NewFromTemplate { .. }
                    | SessionCommand::ListTemplates
                    | SessionCommand::EditPreset { .. }
            )
    )
}

/// Headless requests that change the project or write a file. Before each,
/// the server checks that the app has not started meanwhile.
fn mutates(payload: &RequestPayload) -> bool {
    matches!(
        payload,
        RequestPayload::Command(_) | RequestPayload::Batch { .. } | RequestPayload::Session(_)
    )
}

impl Studio {
    /// Picks the mode on first use: live when the app answers `hello`,
    /// headless when the socket is missing or stale.
    fn backend(&mut self) -> Result<&mut Backend, ToolError> {
        if self.backend.is_none() {
            let backend = probe()?;
            self.backend = Some(backend);
        }
        self.backend
            .as_mut()
            .ok_or_else(|| ToolError::Unexpected("backend missing".into()))
    }

    /// Current mode, probing first if needed.
    pub fn mode(&mut self) -> Result<ModeName, ToolError> {
        Ok(match self.backend()? {
            Backend::Live(_) => ModeName::Live,
            Backend::Headless { .. } => ModeName::Headless,
        })
    }

    /// Mode, file and history state.
    pub fn status(&mut self) -> Result<ConnectionStatus, ToolError> {
        let mode = self.mode()?;
        let needs_open = matches!(
            self.backend,
            Some(Backend::Headless {
                needs_open: true,
                ..
            })
        );
        let status = match self.request(RequestPayload::Status)? {
            Response::Status(status) => status,
            other => return Err(ToolError::Unexpected(format!("{other:?}"))),
        };
        let hint = match (mode, needs_open) {
            (_, true) => "The app went away. Call open_project or new_project before editing.",
            (ModeName::Live, false) => {
                "Edits show up in the running app at once and undo with Cmd+Z."
            }
            (ModeName::Headless, false) => {
                "No app is running. Edits go to a project held by this server; \
                 call open_project to edit a file, save_project to keep the work."
            }
        };
        Ok(ConnectionStatus {
            mode,
            socket_path: socket(),
            project_path: status.path,
            dirty: status.dirty,
            undo_steps: status.undo_steps,
            needs_open,
            engine: status.engine,
            hint,
        })
    }

    /// Sends one request to the current backend after the path rules pass.
    pub fn request(&mut self, payload: RequestPayload) -> Result<Response, ToolError> {
        check_request(&payload, || Ok(studio_library::load_config()?))?;
        if let RequestPayload::Library(read) = payload {
            return self.library_query(read);
        }
        match self.backend()? {
            Backend::Live(client) => match client.send(payload.clone()) {
                Ok(result) => Ok(result?),
                Err(ToolError::Io(error)) => {
                    tracing::warn!(%error, "live request not delivered; reconnecting once");
                    self.reconnect(Some(payload))
                }
                Err(ToolError::Unanswered(error)) => {
                    tracing::warn!(%error, "live request unanswered; reconnecting without resend");
                    match self.reconnect(None) {
                        Ok(_) => Err(ToolError::Unanswered(error)),
                        Err(lost) => Err(lost),
                    }
                }
                Err(error) => Err(error),
            },
            Backend::Headless {
                session,
                needs_open,
            } => {
                if *needs_open && !allowed_without_project(&payload) {
                    return Err(ToolError::NeedsOpen);
                }
                if mutates(&payload) && app_answers() {
                    if *needs_open {
                        // No headless work to keep: the next call goes to the app.
                        self.backend = None;
                        return Err(ToolError::AppRunning);
                    }
                    // Never switch mid-session: a save meant for the headless
                    // project must not reach the app's project.
                    return Err(ToolError::AppRunningHeadlessKept);
                }
                let opens = matches!(
                    payload,
                    RequestPayload::Session(
                        SessionCommand::New { .. }
                            | SessionCommand::Open { .. }
                            | SessionCommand::OpenPackage { .. }
                            | SessionCommand::ImportFlp { .. }
                            | SessionCommand::NewFromTemplate { .. }
                    )
                );
                let response = session.handle(payload)?;
                if opens {
                    *needs_open = false;
                }
                Ok(response)
            }
        }
    }

    /// Reconnects once. With a payload that never reached the app, resends
    /// it; without one, only restores the connection. When the app is gone,
    /// switches to headless and requires a project to be opened.
    fn reconnect(&mut self, payload: Option<RequestPayload>) -> Result<Response, ToolError> {
        if let Some(path) = socket()
            && let SocketState::Accepting(stream) = socket_state(&path)
            && let Ok(mut client) = LiveClient::handshake(stream)
        {
            let Some(payload) = payload else {
                self.backend = Some(Backend::Live(client));
                return Ok(Response::Done);
            };
            if let Ok(result) = client.send(payload) {
                self.backend = Some(Backend::Live(client));
                return Ok(result?);
            }
        }
        self.backend = Some(Backend::Headless {
            session: new_session(),
            needs_open: true,
        });
        Err(ToolError::Disconnected)
    }

    /// A copy of the open project, for tools that plan against all of it.
    ///
    /// Headless: the session's project. Live: the protocol has no full
    /// project read, so the copy is loaded from the project's file, and only
    /// when the app reports it saved without unsaved changes. Ids predicted
    /// from the copy then match the app, since the id counter is saved.
    pub fn project_copy(&mut self) -> Result<Project, ToolError> {
        match self.backend()? {
            Backend::Headless {
                needs_open: true, ..
            } => return Err(ToolError::NeedsOpen),
            Backend::Headless { session, .. } => return Ok(session.project().clone()),
            Backend::Live(_) => {}
        }
        let status = match self.request(RequestPayload::Status)? {
            Response::Status(status) => status,
            other => return Err(ToolError::Unexpected(format!("{other:?}"))),
        };
        let path = match (status.path, status.dirty) {
            (None, _) => return Err(ToolError::LiveUnsaved("has never been saved")),
            (Some(_), true) => return Err(ToolError::LiveUnsaved("has unsaved changes")),
            (Some(path), false) => path,
        };
        let loaded = studio_project::load_project(&path)?;
        if !loaded.missing_samples.is_empty() {
            return Err(ToolError::MissingSamples(loaded.missing_samples.len()));
        }
        Ok(loaded.project)
    }

    /// The processors renders made in this server use.
    pub fn registry(&self) -> Arc<Registry> {
        hosted_registry()
    }

    /// Library folder list, read fresh from the config file.
    pub fn library_config(&self) -> Result<LibraryConfig, ToolError> {
        Ok(studio_library::load_config()?)
    }

    /// The scanned library, scanning on first use or when `rescan` is set.
    pub fn library(&mut self, rescan: bool) -> Result<&Library, ToolError> {
        let library = match self.library.take() {
            Some(library) if !rescan => library,
            _ => {
                tracing::info!("scanning the sample library");
                Library::scan(self.library_config()?)
            }
        };
        Ok(self.library.insert(library))
    }

    fn library_query(&mut self, read: LibraryQuery) -> Result<Response, ToolError> {
        if matches!(read, LibraryQuery::Folders) {
            let config = self.library_config()?;
            return Ok(query_library(&config.folders, &Default::default(), read)?);
        }
        let library = self.library(false)?;
        Ok(query_library(
            &library.config.folders,
            &library.index,
            read,
        )?)
    }

    /// The on-disk analysis cache.
    pub fn analysis_cache(&mut self) -> Result<&AnalysisCache, ToolError> {
        let cache = match self.cache.take() {
            Some(cache) => cache,
            None => AnalysisCache::open()?,
        };
        Ok(self.cache.insert(cache))
    }
}

fn app_answers() -> bool {
    socket().is_some_and(|path| matches!(socket_state(&path), SocketState::Accepting(_)))
}

fn probe() -> Result<Backend, ToolError> {
    let Some(path) = socket() else {
        return Ok(headless());
    };
    match socket_state(&path) {
        SocketState::Accepting(stream) => {
            let client = LiveClient::handshake(stream)?;
            tracing::info!(path = %path.display(), "live mode: connected to the app");
            Ok(Backend::Live(client))
        }
        SocketState::Absent | SocketState::Stale => Ok(headless()),
    }
}

fn headless() -> Backend {
    tracing::info!("headless mode: no app answers on the control socket");
    Backend::Headless {
        session: new_session(),
        needs_open: false,
    }
}
