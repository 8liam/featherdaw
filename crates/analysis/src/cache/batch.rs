//! Analyze every audio file under a folder.

use std::path::{Path, PathBuf};

use studio_utils::parallel;

use super::types::AnalysisCache;
use crate::config::{AUDIO_EXTENSIONS, FILES_AT_ONCE, SKIPPED_DIR_NAMES};
use crate::error::AnalysisError;
use crate::types::{BatchOutcome, BatchProgress, BatchReport};

/// Analyzes every audio file under `root`, skipping unchanged cached ones.
///
/// Several files are analyzed at once and reported in sorted path order,
/// on the calling thread. Names starting with a dot (and
/// macOS `._` sidecars) and `__MACOSX` folders are skipped, as the library
/// scanner does. A file that fails is recorded in
/// the report and the batch goes on. `progress` runs after each file.
/// Fails only when `root` cannot be walked at all.
pub fn analyze_folder(
    cache: &AnalysisCache,
    root: &Path,
    mut progress: impl FnMut(BatchProgress<'_>),
) -> Result<BatchReport, AnalysisError> {
    let files = audio_files(root)?;
    let total = files.len();
    let mut report = BatchReport::default();
    let mut done = 0;
    let analyze = |path: &PathBuf| cache.get_or_analyze(path);
    let workers = parallel::all_cores().min(FILES_AT_ONCE);
    parallel::for_each(&files, workers, analyze, |path, result| {
        done += 1;
        let outcome = match &result {
            Ok((_, true)) => {
                report.cached += 1;
                BatchOutcome::Cached
            }
            Ok((_, false)) => {
                report.analyzed += 1;
                BatchOutcome::Analyzed
            }
            Err(error) => {
                tracing::debug!(%error, path = %path.display(), "analysis failed");
                report.failed.push((path.clone(), error.to_string()));
                BatchOutcome::Failed
            }
        };
        progress(BatchProgress {
            done,
            total,
            path,
            outcome,
            analysis: result.as_ref().ok().map(|(analysis, _)| analysis),
        });
    });
    Ok(report)
}

fn audio_files(root: &Path) -> Result<Vec<PathBuf>, AnalysisError> {
    std::fs::metadata(root).map_err(|error| AnalysisError::io(root, error))?;
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || visible(entry))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file() && is_audio(entry.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    Ok(files)
}

fn visible(entry: &walkdir::DirEntry) -> bool {
    let name = entry.file_name();
    !name.as_encoded_bytes().starts_with(b".")
        && !SKIPPED_DIR_NAMES.iter().any(|skipped| name == *skipped)
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            AUDIO_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}
