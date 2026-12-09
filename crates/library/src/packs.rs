//! Installed sample packs and their portable project references.

use std::path::{Path, PathBuf};

const PREFIX: &str = "pack:/";

/// File name of the bundled demo project.
pub const DEMO_FILE: &str = "night-drive.osp";

/// A folder shipped with the executable, or the source tree's copy in development.
fn resource_dir(name: &str) -> Option<PathBuf> {
    let installed = std::env::current_exe().ok().and_then(|exe| {
        let bin = exe.parent()?;
        #[cfg(target_os = "macos")]
        let dir = bin.join("../Resources").join(name);
        #[cfg(target_os = "windows")]
        let dir = bin.join(name);
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let dir = bin.join("../share/openstudio").join(name);
        dir.canonicalize().ok().filter(|path| path.is_dir())
    });
    installed.or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(name)
            .canonicalize()
            .ok()
            .filter(|path| path.is_dir())
    })
}

/// The root shipped with the executable, or the source tree's copy in development.
pub fn root() -> Option<PathBuf> {
    resource_dir("packs")
}

/// The bundled demo project, if it is installed.
pub fn demo_song() -> Option<PathBuf> {
    Some(resource_dir("demo")?.join(DEMO_FILE)).filter(|path| path.is_file())
}

/// The relative part of a pack reference, including references to missing files.
pub fn relative_reference(path: &Path) -> Option<&str> {
    path.to_str()?.strip_prefix(PREFIX)
}

/// Encodes a sample inside the packs root with platform-independent separators.
pub fn reference_for(root: &Path, path: &Path) -> Option<PathBuf> {
    let canonical;
    let relative = if let Ok(relative) = path.strip_prefix(root) {
        relative
    } else {
        canonical = path.canonicalize().ok()?;
        canonical.strip_prefix(root).ok()?
    };
    let mut reference = String::from(PREFIX);
    for part in relative.components() {
        if reference.len() > PREFIX.len() {
            reference.push('/');
        }
        reference.push_str(part.as_os_str().to_str()?);
    }
    valid_relative(reference.strip_prefix(PREFIX)?).then(|| reference.into())
}

/// Finds a referenced file inside the current packs root.
pub fn resolve_reference(root: &Path, relative: &str) -> Option<PathBuf> {
    if !valid_relative(relative) {
        return None;
    }
    let candidate = root.join(relative).canonicalize().ok()?;
    (candidate.starts_with(root) && candidate.is_file()).then_some(candidate)
}

fn valid_relative(relative: &str) -> bool {
    !relative.contains(['\\', ':'])
        && relative
            .split('/')
            .all(|part| !matches!(part, "" | "." | ".."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_survives_moving_the_installation() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().canonicalize().unwrap();
        let old = directory.join("old/packs");
        let moved = directory.join("moved");
        let sample = old.join("Drums/Kick.wav");
        std::fs::create_dir_all(sample.parent().unwrap()).unwrap();
        std::fs::write(&sample, []).unwrap();
        let reference = reference_for(&old, &sample).unwrap();
        assert_eq!(reference, Path::new("pack:/Drums/Kick.wav"));
        std::fs::rename(directory.join("old"), &moved).unwrap();
        let root = moved.join("packs");
        assert_eq!(
            resolve_reference(&root, relative_reference(&reference).unwrap()),
            Some(root.join("Drums/Kick.wav"))
        );
        for relative in [
            "../outside.wav",
            "D:/file.wav",
            "/Drums/Kick.wav",
            "Drums//Kick.wav",
        ] {
            assert!(resolve_reference(&root, relative).is_none());
        }
    }
}
