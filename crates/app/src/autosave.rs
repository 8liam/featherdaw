//! Backup snapshots and the clean-exit marker.

use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use studio_core::Project;
use studio_project::save_project;

const DIRECTORY: &str = "autosave";
const MINUTES_FILE: &str = "autosave-minutes";
const MARKER: &str = "session";
const RUNNING: &[u8] = b"running";
const CLEAN: &[u8] = b"clean";
const DEFAULT_MINUTES: u32 = 5;
const LIMIT: usize = 10;
const TIMESTAMP_WIDTH: usize = 20;
const EXTENSION: &str = "osp";

pub(crate) struct Autosave {
    pub(crate) directory: PathBuf,
    pub(crate) interval: Duration,
    pub(crate) recovery: Option<PathBuf>,
}

impl Autosave {
    pub(crate) fn start(config: &Path, cx: &gpui::App) -> anyhow::Result<Self> {
        let directory = directory(config);
        fs::create_dir_all(&directory)?;
        let (mut marker, crashed) = begin_session(&directory.join(MARKER))?;
        cx.on_app_quit(move |_| {
            if let Err(error) = write_marker(&mut marker, CLEAN) {
                tracing::warn!(%error, "could not mark a clean exit");
            }
            async {}
        })
        .detach();
        let recovery = if crashed {
            backups(&directory)?.pop().map(|(_, path)| path)
        } else {
            None
        };
        Ok(Self {
            directory,
            interval: Duration::from_secs(u64::from(interval_minutes(config)?) * 60),
            recovery,
        })
    }
}

/// Where backups go.
pub(crate) fn directory(config: &Path) -> PathBuf {
    config.join(DIRECTORY)
}

/// Writes the backup interval. The next launch uses it.
pub(crate) fn set_interval_minutes(config: &Path, minutes: u32) -> io::Result<()> {
    fs::write(config.join(MINUTES_FILE), format!("{minutes}\n"))
}

/// Minutes between backups, writing the default on first use.
pub(crate) fn interval_minutes(config: &Path) -> io::Result<u32> {
    let path = config.join(MINUTES_FILE);
    match File::create_new(&path) {
        Ok(mut file) => writeln!(file, "{DEFAULT_MINUTES}")?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    Ok(fs::read_to_string(path)?
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|minutes| *minutes > 0)
        .unwrap_or(DEFAULT_MINUTES))
}

fn begin_session(path: &Path) -> anyhow::Result<(File, bool)> {
    let mut marker = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    // A simultaneous instance must leave the active instance's marker and backups alone.
    marker.try_lock()?;
    let mut previous = Vec::new();
    marker.read_to_end(&mut previous)?;
    let crashed = !previous.is_empty() && previous != CLEAN;
    write_marker(&mut marker, RUNNING)?;
    Ok((marker, crashed))
}

fn write_marker(file: &mut File, marker: &[u8]) -> io::Result<()> {
    file.rewind()?;
    file.write_all(marker)?;
    file.set_len(marker.len() as u64)?;
    file.sync_all()
}

pub(crate) fn write_backup(
    directory: &Path,
    project: &Project,
    source: Option<&Path>,
) -> anyhow::Result<()> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros();
    write_snapshot(directory, project, source, stamp)
}

fn write_snapshot(
    directory: &Path,
    project: &Project,
    source: Option<&Path>,
    stamp: u128,
) -> anyhow::Result<()> {
    let name = source.and_then(Path::file_stem).map_or_else(
        || project.meta.name.as_str().into(),
        |stem| stem.to_string_lossy(),
    );
    let name = name.replace(['/', '\\', '<', '>', ':', '"', '|', '?', '*'], "_");
    // Keep the staged file in the same directory so project-relative paths work
    // after publication. A unique name and hard link avoid overwriting any file.
    let staged = tempfile::Builder::new()
        .prefix(".autosave-")
        .tempfile_in(directory)?
        .into_temp_path();
    save_project(project, &staged)?;
    let target = directory.join(format!("{name}-{stamp:0TIMESTAMP_WIDTH$}.{EXTENSION}"));
    fs::hard_link(&staged, &target)?;
    let snapshots = backups(directory)?;
    let remove = snapshots.len().saturating_sub(LIMIT);
    let source = source.and_then(|path| path.canonicalize().ok());
    for (_, path) in snapshots
        .into_iter()
        .filter(|(_, path)| {
            source
                .as_ref()
                .is_none_or(|source| path.canonicalize().ok().as_ref() != Some(source))
        })
        .take(remove)
    {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn backups(directory: &Path) -> io::Result<Vec<(u128, PathBuf)>> {
    let mut snapshots = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == EXTENSION)
            && let Some((_, stamp)) = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|stem| stem.rsplit_once('-'))
            && stamp.len() == TIMESTAMP_WIDTH
            && let Ok(stamp) = stamp.parse()
        {
            snapshots.push((stamp, path));
        }
    }
    snapshots.sort_unstable();
    Ok(snapshots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_latest_ten_and_leaves_project_file_alone() {
        let config = tempfile::tempdir().unwrap();
        let directory = config.path().join(DIRECTORY);
        fs::create_dir(&directory).unwrap();
        let source = config.path().join("song.osp");
        fs::write(&source, b"user project").unwrap();
        let project = Project::new_default();
        for stamp in 1..=13 {
            write_snapshot(&directory, &project, Some(&source), stamp).unwrap();
        }
        assert_eq!(fs::read(&source).unwrap(), b"user project");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), LIMIT);
        let stamps: Vec<_> = backups(&directory)
            .unwrap()
            .into_iter()
            .map(|(stamp, _)| stamp)
            .collect();
        assert_eq!(stamps, (4..=13).collect::<Vec<_>>());
    }

    #[test]
    fn detects_an_unclean_exit_and_ignores_a_clean_exit() {
        let config = tempfile::tempdir().unwrap();
        let path = config.path().join(MARKER);
        let (marker, crashed) = begin_session(&path).unwrap();
        assert!(!crashed);
        assert!(begin_session(&path).is_err());
        drop(marker);

        let (mut marker, crashed) = begin_session(&path).unwrap();
        assert!(crashed);
        write_marker(&mut marker, CLEAN).unwrap();
        drop(marker);

        let (_, crashed) = begin_session(&path).unwrap();
        assert!(!crashed);
    }

    #[test]
    fn persists_the_default_and_reads_a_custom_interval() {
        let config = tempfile::tempdir().unwrap();
        assert_eq!(interval_minutes(config.path()).unwrap(), 5);
        let path = config.path().join(MINUTES_FILE);
        assert_eq!(fs::read_to_string(&path).unwrap().trim(), "5");
        fs::write(&path, "8\n").unwrap();
        assert_eq!(interval_minutes(config.path()).unwrap(), 8);
    }
}
