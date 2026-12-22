//! Sandbox limits and timing.

use std::time::Duration;

/// Flag that turns the app binary into the host of one plugin.
pub(super) const SANDBOX_FLAG: &str = "--sandbox-plugin";
/// Blocks the ring holds. The helper may fall this many blocks behind before
/// blocks are skipped.
pub(super) const RING_BLOCKS: u64 = 8;
/// Events in one ring block: a full engine block plus the kept ones.
pub(super) const RING_EVENTS: usize = 2 * KEPT_EVENTS;
/// Events kept for the next block: parameters set between blocks, and what a
/// skipped block must not lose.
pub(super) const KEPT_EVENTS: usize = studio_plugin::config::MAX_EVENTS_PER_BLOCK;
/// Checks of the reply between two looks at the clock.
pub(super) const SPINS: u32 = 64;
/// Shortest time the audio thread waits for a block. Longer blocks wait for
/// as long as they play.
pub(super) const MIN_WAIT: Duration = Duration::from_millis(1);
/// How long an offline render waits for one block.
pub(super) const OFFLINE_WAIT: Duration = Duration::from_secs(30);
/// An offline render spins this long for a block, then sleeps between looks.
pub(super) const OFFLINE_SPIN: Duration = Duration::from_millis(1);
/// Sleep between looks at the reply in an offline render.
pub(super) const OFFLINE_SLEEP: Duration = Duration::from_micros(100);
/// A helper that finishes no block for this long has hung.
pub(super) const HANG_AFTER: Duration = Duration::from_secs(5);
/// How long a plugin may take to load.
pub(super) const CREATE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the UI waits for a plugin to save its state or open its editor.
pub(super) const CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the UI waits for the text of a value.
pub(super) const TEXT_TIMEOUT: Duration = Duration::from_millis(40);
/// Pause in asking for value texts after one took too long.
pub(super) const TEXT_RETRY: Duration = Duration::from_secs(1);
/// Value texts kept, so a repaint asks the helper nothing.
pub(super) const TEXT_CACHE: usize = 4096;
/// How long a write to the helper may block.
pub(super) const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
/// How long a helper may take to end once it is no longer needed.
pub(super) const EXIT_TIMEOUT: Duration = Duration::from_secs(2);
/// How often an ending process or thread is checked.
pub(super) const EXIT_POLL: Duration = Duration::from_millis(10);
/// Idle rate of the plugin's main thread.
pub(super) const IDLE_INTERVAL: Duration = Duration::from_millis(50);
/// Idle rate while the plugin's editor is open.
pub(super) const EDITOR_INTERVAL: Duration = Duration::from_millis(4);
/// How often a changed plugin sends its state, for a reload after a crash.
pub(super) const STATE_INTERVAL: Duration = Duration::from_secs(3);
/// Longest control message, so a broken peer cannot ask for all memory.
pub(super) const MAX_MESSAGE_BYTES: usize = 1 << 30;
/// Exit code of a helper that could not start.
pub(super) const HELPER_FAILED: u8 = 3;
/// Shown when the helper stopped answering.
pub(super) const HUNG: &str = "the plugin stopped responding";
/// Shown while the exit status is not known yet.
pub(super) const ENDED: &str = "the plugin process ended";
