//! Package types.

use std::path::PathBuf;

/// What `export_package` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageReport {
    /// The zip file.
    pub path: PathBuf,
    /// Sample, impulse and patch files bundled with the project.
    pub files: usize,
    /// Referenced files that were not found, so the package lacks them.
    pub missing: Vec<PathBuf>,
}
