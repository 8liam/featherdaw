//! Runs a hosted plugin in a helper process, so its crash does not end the
//! app.
//!
//! The helper is the app binary started with `--sandbox-plugin`, one process
//! per plugin instance. Audio, notes and parameters cross in a ring of blocks
//! in shared memory; the app's audio thread posts a block and waits for that
//! same block, so the sandbox adds no latency. Value texts, state and the
//! editor go over a socket. When the helper ends, the processor plays silence
//! and the controller reports `SandboxStatus::Crashed`.
//!
//! Unix only. On other platforms plugins always run in the app.

mod config;
mod controller;
mod helper;
mod launch;
mod processor;
#[allow(unsafe_code)]
mod shared;
#[allow(unsafe_code)]
mod sys;
mod wire;

pub use helper::{ResolvePlugin, run_sandbox_helper_with};
pub(crate) use launch::launch;
pub use sys::request_realtime;
