//! Finding samples that moved.

use std::path::PathBuf;

use studio_core::{Project, SampleId};

/// Repoints missing samples and returns those still missing.
pub fn resolve_missing_samples(
    _project: &mut Project,
    _search_roots: &[PathBuf],
) -> Vec<SampleId> {
    // STUB(D): try the relative path, then search each root.
    Vec::new()
}
