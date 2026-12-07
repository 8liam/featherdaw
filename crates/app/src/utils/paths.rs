//! File name rules for saving and exporting.

use std::path::{Path, PathBuf};

use super::config::{FIRST_VERSION, VERSION_SEPARATOR};

/// `path` with `extension`, unless it already has it.
pub(crate) fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    let matches = path
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension));
    if matches {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}

/// The next free numbered sibling of `path`: `song.osp` gives `song_2.osp`,
/// and `song_2.osp` gives `song_3.osp`.
pub(crate) fn next_version(path: &Path, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path.extension().map(|ext| ext.to_string_lossy());
    let (base, number) = stem
        .rsplit_once(VERSION_SEPARATOR)
        .and_then(|(base, number)| Some((base, number.parse::<u32>().ok()?)))
        .map_or((stem.as_ref(), FIRST_VERSION), |(base, number)| {
            (base, number.saturating_add(1))
        });
    let mut number = number;
    loop {
        let mut name = format!("{base}{VERSION_SEPARATOR}{number}");
        if let Some(extension) = &extension {
            name = format!("{name}.{extension}");
        }
        let candidate = path.with_file_name(name);
        if !taken(&candidate) || number == u32::MAX {
            return candidate;
        }
        number += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_count_up_and_skip_taken_names() {
        let free = |_: &Path| false;
        assert_eq!(
            next_version(Path::new("/a/song.osp"), free),
            Path::new("/a/song_2.osp")
        );
        assert_eq!(
            next_version(Path::new("/a/my_song_2.osp"), free),
            Path::new("/a/my_song_3.osp")
        );
        let taken = |path: &Path| path.ends_with("song_2.osp");
        assert_eq!(
            next_version(Path::new("song.osp"), taken),
            Path::new("song_3.osp")
        );
    }

    #[test]
    fn adds_a_missing_extension_only() {
        assert_eq!(with_extension("a.v1".into(), "osp"), Path::new("a.v1.osp"));
        assert_eq!(with_extension("a.OSP".into(), "osp"), Path::new("a.OSP"));
    }
}
