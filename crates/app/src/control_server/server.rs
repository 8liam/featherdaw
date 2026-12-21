//! The Unix socket listener and connection threads.

use std::fs;
use std::io::{self, BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use studio_control::protocol_config::{LINE_TERMINATOR, PROTOCOL_VERSION, SOCKET_MODE};
use studio_control::{
    AudioProbes, ControlError, Outcome, Request, RequestId, RequestPayload, Response,
    ResponseEnvelope, WireError, decode_request, encode_line, probe_audio_clips,
};

use super::config::{
    ACCEPT_THREAD, APP_GONE, CLIENT_THREAD, ID_FIELD, IDLE_TIMEOUT, MAX_CONNECTIONS,
    MAX_LINE_BYTES, NOT_GREETED, NOT_UTF8, PRIVATE_DIR_MODE, Refusal, TEMP_SOCKET_NAME, UNKNOWN_ID,
    WRITE_TIMEOUT,
};
use super::types::{ControlServer, Job, Reply, StartError};

impl From<Refusal> for WireError {
    fn from(refusal: Refusal) -> Self {
        Self {
            code: refusal.code,
            message: refusal.message.into(),
        }
    }
}

/// Converts a control layer failure for the wire.
pub(crate) fn wire(error: ControlError) -> WireError {
    WireError::from(&error)
}

impl ControlServer {
    /// Listens at `path` and hands each request to `jobs`. Refuses to take
    /// over a socket another instance answers on; removes a stale one.
    pub(crate) fn start(
        path: PathBuf,
        jobs: async_channel::Sender<Job>,
    ) -> Result<Self, StartError> {
        let io = |source| StartError::Io {
            path: path.clone(),
            source,
        };
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return Err(StartError::InUse(path));
            }
            fs::remove_file(&path).map_err(io)?;
        }
        // Bind inside a folder only the user can enter and restrict the
        // socket before it appears at the real path, so no other user can
        // connect in between: a new socket takes its mode from the umask.
        let (hidden, listener) = Hidden::bind(&path).map_err(io)?;
        let placed = fs::set_permissions(&hidden.socket, fs::Permissions::from_mode(SOCKET_MODE))
            .map_err(io)
            .and_then(|()| place(&hidden.socket, &path))
            .and_then(|()| fs::metadata(&path).map_err(io));
        // After a hard link the temporary name is a second name for the
        // socket; on failure it is all that is left. Either way it goes,
        // with its folder, when `hidden` drops.
        drop(hidden);
        let inode = placed?.ino();
        let stop = Arc::new(AtomicBool::new(false));
        let accept_stop = Arc::clone(&stop);
        thread::Builder::new()
            .name(ACCEPT_THREAD.into())
            .spawn(move || accept(&listener, &jobs, &accept_stop))
            .map_err(io)?;
        Ok(Self { path, inode, stop })
    }
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wakes the accept thread so it sees the flag and exits.
        let _ = UnixStream::connect(&self.path);
        let ours = fs::metadata(&self.path).is_ok_and(|metadata| metadata.ino() == self.inode);
        if ours && let Err(error) = fs::remove_file(&self.path) {
            tracing::warn!(%error, path = %self.path.display(), "could not remove control socket");
        }
    }
}

/// The temporary name of a socket: `.<pid>/s` next to its real path, in a
/// folder only the user can enter. The folder name holds the process id, so
/// two instances starting together never share it, and the path is no
/// longer than the socket's own name, so it fits the socket address limit
/// too. Dropping it removes the temporary name and the folder.
pub(super) struct Hidden {
    pub(super) folder: PathBuf,
    pub(super) socket: PathBuf,
}

impl Hidden {
    /// Binds a socket under the temporary name of `path`.
    pub(super) fn bind(path: &Path) -> io::Result<(Self, UnixListener)> {
        let folder = path.with_file_name(format!(".{}", std::process::id()));
        // A crash can leave the folder behind; anything else at the name is
        // removed too, without following a link.
        match fs::symlink_metadata(&folder) {
            Ok(metadata) if metadata.is_dir() => {
                let _ = fs::remove_file(folder.join(TEMP_SOCKET_NAME));
                fs::remove_dir(&folder)?;
            }
            Ok(_) => fs::remove_file(&folder)?,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        fs::DirBuilder::new()
            .mode(PRIVATE_DIR_MODE)
            .create(&folder)?;
        let hidden = Self {
            socket: folder.join(TEMP_SOCKET_NAME),
            folder,
        };
        let listener = UnixListener::bind(&hidden.socket)?;
        Ok((hidden, listener))
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket);
        let _ = fs::remove_dir(&self.folder);
    }
}

/// Gives the socket bound at `temp` the name `path`. A hard link fails when
/// `path` exists, so a socket another instance placed meanwhile is never
/// replaced; a stale file left by a crash is removed once.
pub(super) fn place(temp: &Path, path: &Path) -> Result<(), StartError> {
    let io = |source| StartError::Io {
        path: path.to_path_buf(),
        source,
    };
    let in_use = |error: io::Error| match error.kind() {
        ErrorKind::AlreadyExists => StartError::InUse(path.to_path_buf()),
        _ => io(error),
    };
    match fs::hard_link(temp, path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            if UnixStream::connect(path).is_ok() {
                return Err(StartError::InUse(path.to_path_buf()));
            }
            fs::remove_file(path).map_err(io)?;
            fs::hard_link(temp, path).map_err(in_use)
        }
        Err(error) => Err(io(error)),
    }
}

/// One live connection. Dropping it frees the slot, also when the
/// connection thread panics or never starts.
struct Slot(Arc<AtomicUsize>);

impl Slot {
    /// Takes a slot, or `None` when `MAX_CONNECTIONS` are live.
    fn take(live: &Arc<AtomicUsize>) -> Option<Self> {
        live.try_update(Ordering::AcqRel, Ordering::Acquire, |count| {
            (count < MAX_CONNECTIONS).then_some(count + 1)
        })
        .ok()
        .map(|_| Self(Arc::clone(live)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn accept(listener: &UnixListener, jobs: &async_channel::Sender<Job>, stop: &AtomicBool) {
    let live = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!(%error, "control socket accept failed");
                continue;
            }
        };
        let Some(slot) = Slot::take(&live) else {
            tracing::warn!(
                MAX_CONNECTIONS,
                "too many control connections; closing a new one"
            );
            drop(stream);
            continue;
        };
        let jobs = jobs.clone();
        let spawned = thread::Builder::new()
            .name(CLIENT_THREAD.into())
            .spawn(move || {
                let _slot = slot;
                if let Err(error) = serve(stream, &jobs) {
                    tracing::debug!(%error, "control connection closed");
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "could not start a control connection thread");
        }
    }
}

/// Sets how long a connection may wait on its client. A client that stops
/// reading its replies would otherwise hold its thread and slot for good.
pub(super) fn set_timeouts(stream: &UnixStream) -> io::Result<()> {
    stream.set_read_timeout(Some(IDLE_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))
}

/// Answers requests on one connection in order until it closes.
fn serve(stream: UnixStream, jobs: &async_channel::Sender<Job>) -> io::Result<()> {
    set_timeouts(&stream)?;
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    let mut greeted = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        // One byte over the limit tells a long line from one that fits.
        let limit = (MAX_LINE_BYTES + 2) as u64;
        let read = reader
            .by_ref()
            .take(limit)
            .read_until(LINE_TERMINATOR as u8, &mut line)?;
        if read == 0 {
            return Ok(());
        }
        let ended = line.last() == Some(&(LINE_TERMINATOR as u8));
        let body = if ended {
            &line[..line.len() - 1]
        } else {
            &line[..]
        };
        if body.len() > MAX_LINE_BYTES {
            let error = wire(ControlError::LineTooLong(body.len()));
            send(&mut writer, RequestId(UNKNOWN_ID), Err(error))?;
            return Ok(());
        }
        let Ok(text) = std::str::from_utf8(body) else {
            send(&mut writer, RequestId(UNKNOWN_ID), Err(NOT_UTF8.into()))?;
            continue;
        };
        if text.trim().is_empty() {
            continue;
        }
        let (id, reply) = match decode_request(text) {
            Ok(Request { id, payload }) => (id, answer(payload, &mut greeted, jobs)),
            Err(error) => (id_of(text), Err(wire(error))),
        };
        send(&mut writer, id, reply)?;
    }
}

fn answer(payload: RequestPayload, greeted: &mut bool, jobs: &async_channel::Sender<Job>) -> Reply {
    match payload {
        RequestPayload::Hello { protocol_version } => {
            if protocol_version != PROTOCOL_VERSION {
                return Err(wire(ControlError::ProtocolVersion {
                    client: protocol_version,
                    server: PROTOCOL_VERSION,
                }));
            }
            *greeted = true;
            Ok(Response::Hello {
                protocol_version: PROTOCOL_VERSION,
                live: true,
            })
        }
        _ if !*greeted => Err(NOT_GREETED.into()),
        payload => {
            let probes = match &payload {
                RequestPayload::Command(command) => {
                    probe_audio_clips(std::slice::from_ref(command))
                }
                RequestPayload::Batch { commands, .. } => probe_audio_clips(commands),
                _ => AudioProbes::new(),
            };
            let (reply, answer) = async_channel::bounded(1);
            let job = Job {
                payload,
                probes,
                reply,
            };
            if jobs.send_blocking(job).is_err() {
                return Err(APP_GONE.into());
            }
            answer
                .recv_blocking()
                .unwrap_or_else(|_| Err(APP_GONE.into()))
        }
    }
}

/// The id of a line that did not decode, so the client can still match it.
fn id_of(text: &str) -> RequestId {
    let id = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| value.get(ID_FIELD).and_then(serde_json::Value::as_u64));
    RequestId(id.unwrap_or(UNKNOWN_ID))
}

fn send(writer: &mut UnixStream, id: RequestId, reply: Reply) -> io::Result<()> {
    let result = match reply {
        Ok(response) => Outcome::Ok(Box::new(response)),
        Err(error) => Outcome::Error(error),
    };
    let envelope = ResponseEnvelope { id, result };
    let line = match encode_line(&envelope) {
        Ok(line) => line,
        // A response too large to send still gets an answer.
        Err(error) => encode_line(&ResponseEnvelope {
            id,
            result: Outcome::Error(wire(error)),
        })
        .map_err(io::Error::other)?,
    };
    writer.write_all(line.as_bytes())?;
    writer.flush()
}
