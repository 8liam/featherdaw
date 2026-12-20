//! Constants shared by the plugin hosts.

/// Parameter changes a plugin can queue for the UI between two UI ticks.
/// Later changes are dropped until the UI drains the queue.
pub const PARAM_QUEUE_CAPACITY: usize = 1024;
/// Editor window size when a plugin does not report one, in points.
pub const DEFAULT_EDITOR_SIZE: (u32, u32) = (640, 480);
/// Host name given to plugins.
pub const HOST_NAME: &str = "FeatherDAW";
/// Host vendor given to plugins.
pub const HOST_VENDOR: &str = "FeatherDAW";
/// Host URL given to plugins.
pub const HOST_URL: &str = "https://github.com/8liam/featherdaw";
/// Host version given to plugins.
pub const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");
/// How deep scans look below each search folder.
pub const MAX_SCAN_DEPTH: usize = 6;
