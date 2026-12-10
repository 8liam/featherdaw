//! Recent projects types.

/// One item of File > Open recent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecentEntry {
    /// The file name.
    pub(crate) name: String,
    /// False when the file is gone.
    pub(crate) available: bool,
}
