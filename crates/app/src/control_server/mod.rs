//! Live control over a local Unix socket: an MCP server sends commands and
//! the app applies them to the open project as undoable edits.
//!
//! Threading: one accept thread and one thread per connection read lines and
//! block on a reply; a foreground task on the gpui main thread applies each
//! request through the stores and answers it.

mod config;
mod handler;
mod server;
mod types;

#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod tests;

use gpui::App;

use config::{DISABLED_VALUE, ENV_VAR, JOB_QUEUE};
use handler::handle;
use types::{ControlServer, Handled, Job};

/// Starts the socket unless `FEATHERDAW_CONTROL=0`. Failures are logged and
/// the app runs without it. The socket file is removed on quit.
pub(crate) fn start(cx: &mut App) {
    if std::env::var(ENV_VAR).is_ok_and(|value| value == DISABLED_VALUE) {
        return;
    }
    let path = match studio_control::socket_path() {
        Ok(path) => path,
        Err(error) => {
            tracing::warn!(%error, "control socket unavailable");
            return;
        }
    };
    let (jobs, queue) = async_channel::bounded(JOB_QUEUE);
    let server = match ControlServer::start(path, jobs) {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, "control socket not started");
            return;
        }
    };
    tracing::info!(path = %server.path.display(), "control socket listening");
    pump(queue, cx);
    let mut server = Some(server);
    cx.on_app_quit(move |_| {
        drop(server.take());
        async {}
    })
    .detach();
}

/// Applies queued requests on the main thread, one at a time.
fn pump(queue: async_channel::Receiver<Job>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(Job {
            payload,
            probes,
            reply,
        }) = queue.recv().await
        {
            match cx.update(|cx| handle(payload, &probes, cx)) {
                Handled::Ready(answer) => {
                    let _ = reply.try_send(answer);
                }
                Handled::Later(task) => {
                    cx.spawn(async move |_| {
                        let _ = reply.try_send(task.await);
                    })
                    .detach();
                }
            }
        }
    })
    .detach();
}
