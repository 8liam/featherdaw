//! Starting a helper for one plugin.

use std::ffi::OsString;
use std::os::fd::{AsFd as _, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use studio_host_common::PluginDescriptor;
use studio_plugin::{PluginError, ProcessSetup, ProcessorInstance, ProcessorState};

use super::config::{CREATE_TIMEOUT, SANDBOX_FLAG, WRITE_TIMEOUT};
use super::controller::{Health, Link, SandboxController};
use super::processor::{Buses, SandboxProcessor};
use super::shared::Shared;
use super::sys;
use super::wire::{Create, CreateError, Created, FromHelper, ToHelper};

/// Names shared memory that no other plugin of this process uses. macOS
/// allows 31 bytes.
fn memory_name() -> String {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("/fdaw-{:x}-{number:x}", std::process::id())
}

/// Removes the name of the shared memory once both sides mapped it, or on
/// failure.
struct MemoryName(String);

impl Drop for MemoryName {
    fn drop(&mut self) {
        sys::unlink_memory(&self.0);
    }
}

/// Starts `helper --sandbox-plugin` and loads the plugin in it.
pub(crate) fn launch(
    helper: &Path,
    descriptor: &PluginDescriptor,
    state: &ProcessorState,
    setup: &ProcessSetup,
) -> Result<ProcessorInstance, PluginError> {
    let failed = |reason: String| PluginError::CreateFailed {
        id: descriptor.processor_id(),
        reason,
    };
    let name = MemoryName(memory_name());
    let start = || -> std::io::Result<_> {
        let shared = Arc::new(Shared::create(&name.0, setup.max_block_frames)?);
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_write_timeout(Some(WRITE_TIMEOUT))?;
        let (wake_reader, wake) = std::io::pipe()?;
        sys::set_nonblocking(wake.as_fd())?;
        // Both channels go in as standard streams, which every platform hands
        // to a child without leaking other descriptors.
        let child = Command::new(helper)
            .arg(OsString::from(SANDBOX_FLAG))
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .stdout(Stdio::from(OwnedFd::from(wake_reader)))
            .spawn()?;
        let health = Health::default();
        let link = Link::start(ours, child, health.clone())?;
        Ok((shared, wake, health, link))
    };
    let (shared, wake, health, mut link) =
        start().map_err(|error| failed(format!("the sandbox did not start: {error}")))?;
    let create = Create {
        descriptor: descriptor.clone(),
        params: state.params.clone(),
        blob: state.blob.0.clone(),
        sample_rate: setup.sample_rate,
        max_block_frames: setup.max_block_frames,
        memory: name.0.clone(),
    };
    let answer = if link.send(&ToHelper::Create(Box::new(create))) {
        link.next(CREATE_TIMEOUT)
    } else {
        None
    };
    let created: Created = match answer {
        Some(FromHelper::Created(Ok(created))) => created,
        Some(FromHelper::Created(Err(CreateError::State(reason)))) => {
            return Err(PluginError::InvalidState {
                id: descriptor.processor_id(),
                reason,
            });
        }
        Some(FromHelper::Created(Err(CreateError::Failed(reason)))) => return Err(failed(reason)),
        _ => {
            link.wait_for_end();
            return Err(failed(health.reason()));
        }
    };
    let buses = Buses {
        sidechain_input: created.sidechain_input,
        accepts_notes: created.accepts_notes,
    };
    let processor = SandboxProcessor::new(
        Arc::clone(&shared),
        Arc::clone(&health.dead),
        wake,
        *setup,
        buses,
    );
    let controller =
        SandboxController::new(link, health, shared, created.params, created.has_editor);
    Ok(ProcessorInstance {
        processor: Box::new(processor),
        controller: Box::new(controller),
    })
}
