//! Path rules applied before a request leaves the server (docs/mcp.md section 7).

use std::path::{Component, Path, PathBuf, Prefix};

use studio_control::{
    AnalyzeAudioSpec, AtlasLayerSpec, AtlasPatchSpec, AudioSourceSpec, AudioToMidiSpec,
    BouncePatternSpec, ChannelSetting, ChopAudioSpec, Command, ConsolidateSpec, LaunchContentSpec,
    LiveCommand, PresetSpec, PrismWavetableSpec, RequestPayload, ResampleSpec, SessionCommand,
    format_of_path,
};
use studio_library::LibraryConfig;

use crate::config::{
    MIDI_EXTENSION, PACKAGE_EXTENSION, PICTURE_EXTENSION, PROJECT_EXTENSION, RENDER_EXTENSION,
};
use crate::error::ToolError;

fn path_error(path: &Path, reason: &'static str) -> ToolError {
    ToolError::Path {
        path: path.to_path_buf(),
        reason,
    }
}

/// Whether `path` starts with a Windows prefix other than a drive letter:
/// a share (`\\server\share`), a device (`\\.\pipe\x`) or another
/// verbatim prefix. Unix paths have no prefix.
fn off_local_drive(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => {
            !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        _ => false,
    }
}

/// An absolute path on a local drive. Even checking that a file on a share
/// exists makes Windows connect to its host and offer the user's
/// credentials, so shares are refused before anything touches the path.
pub fn check_absolute(path: &Path) -> Result<(), ToolError> {
    if !path.is_absolute() {
        return Err(path_error(path, "must be an absolute path"));
    }
    if off_local_drive(path) {
        return Err(path_error(
            path,
            "must be on a local drive, not a network share or device",
        ));
    }
    Ok(())
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
}

/// A file the server will write: absolute, with `extension`, in an existing folder.
pub fn check_output(path: &Path, extension: &'static str) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !has_extension(path, extension) {
        return Err(path_error(
            path,
            match extension {
                RENDER_EXTENSION => "must end in .wav",
                MIDI_EXTENSION => "must end in .mid",
                PACKAGE_EXTENSION => "must end in .zip",
                PICTURE_EXTENSION => "must end in .png",
                _ => "must end in .osp",
            },
        ));
    }
    match path.parent() {
        Some(parent) if parent.is_dir() => Ok(()),
        _ => Err(path_error(path, "its folder does not exist")),
    }
}

/// An audio file a render writes: absolute, with a render format's
/// extension, in an existing folder.
pub fn check_render_output(path: &Path) -> Result<(), ToolError> {
    check_absolute(path)?;
    if format_of_path(path).is_none() {
        return Err(path_error(path, "must end in .wav, .flac, .mp3 or .ogg"));
    }
    match path.parent() {
        Some(parent) if parent.is_dir() => Ok(()),
        _ => Err(path_error(path, "its folder does not exist")),
    }
}

/// A folder renders write into: absolute and existing.
pub fn check_folder(path: &Path) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !path.is_dir() {
        return Err(path_error(path, "folder does not exist"));
    }
    Ok(())
}

/// A project file to open: absolute, `.osp`, existing.
pub fn check_project_file(path: &Path) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !has_extension(path, PROJECT_EXTENSION) {
        return Err(path_error(path, "must end in .osp"));
    }
    if !path.is_file() {
        return Err(path_error(path, "file does not exist"));
    }
    Ok(())
}

/// An FL Studio project to import: absolute, `.flp`, existing. It may be
/// outside the library folders.
pub fn check_flp_file(path: &Path) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !studio_project::is_flp_file(path) {
        return Err(path_error(path, "must end in .flp"));
    }
    if !path.is_file() {
        return Err(path_error(path, "file does not exist"));
    }
    Ok(())
}

/// A package to open: absolute, `.zip`, existing. It may be outside the
/// library folders; the folder to unpack into must be absolute and, if it
/// exists, a folder.
pub fn check_package(path: &Path, dir: Option<&Path>) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !has_extension(path, PACKAGE_EXTENSION) {
        return Err(path_error(path, "must end in .zip"));
    }
    if !path.is_file() {
        return Err(path_error(path, "file does not exist"));
    }
    match dir {
        Some(dir) => {
            check_absolute(dir)?;
            if dir.exists() && !dir.is_dir() {
                return Err(path_error(dir, "is not a folder"));
            }
            Ok(())
        }
        None => Ok(()),
    }
}

/// A MIDI file to import: absolute, `.mid` or `.midi`, existing. It may be
/// outside the library folders.
pub fn check_midi_file(path: &Path) -> Result<(), ToolError> {
    check_absolute(path)?;
    if !studio_project::midi::is_midi_file(path) {
        return Err(path_error(path, "must end in .mid or .midi"));
    }
    if !path.is_file() {
        return Err(path_error(path, "file does not exist"));
    }
    Ok(())
}

fn command_midi(command: &Command) -> Option<&Path> {
    match command {
        Command::ImportMidi { path, .. } => Some(path),
        _ => None,
    }
}

/// Canonical roots of the library folders that exist.
pub fn library_roots(config: &LibraryConfig) -> Vec<PathBuf> {
    config
        .folders
        .iter()
        .filter_map(|folder| std::fs::canonicalize(&folder.path).ok())
        .collect()
}

/// A path inside one of the library folders. Both sides are canonicalized,
/// so symlinks such as macOS `/var` to `/private/var` compare equal.
pub fn check_in_library(path: &Path, config: &LibraryConfig) -> Result<PathBuf, ToolError> {
    check_absolute(path)?;
    let roots = library_roots(config);
    if roots.is_empty() {
        return Err(path_error(
            path,
            "no library folders are set up; add one in the FeatherDAW browser first",
        ));
    }
    let canonical = std::fs::canonicalize(path).map_err(|_| path_error(path, "does not exist"))?;
    if roots.iter().any(|root| canonical.starts_with(root)) {
        Ok(canonical)
    } else {
        Err(path_error(
            path,
            "is outside the library folders; use a path from search_samples or library_folders",
        ))
    }
}

/// User preset files a command reads. They may be outside the library
/// folders, but must be local.
fn command_presets(command: &Command) -> Option<&Path> {
    match command {
        Command::LoadPreset {
            preset: PresetSpec::File { path },
            ..
        }
        | Command::AddInstrumentChannel {
            preset: Some(PresetSpec::File { path }),
            ..
        } => Some(path),
        _ => None,
    }
}

/// Sample, patch and impulse paths a command loads.
fn command_samples(command: &Command) -> Option<&Path> {
    match command {
        Command::AddSamplerChannel { sample, .. }
        | Command::PlaceAudioClip { sample, .. }
        | Command::ReplaceSample { sample, .. }
        | Command::LoadSlicerLoop {
            sample: Some(sample),
            ..
        }
        | Command::LoadDrumPad { sample, .. }
        | Command::LoadGrainSample { sample, .. }
        | Command::SetLaunchSlot {
            content: Some(LaunchContentSpec::Audio { sample, .. }),
            ..
        } => Some(sample),
        Command::SetChannel {
            setting: ChannelSetting::Sample(sample),
            ..
        } => Some(sample),
        Command::SetEffectImpulse {
            file: Some(file), ..
        } => Some(file),
        Command::SetChannel {
            setting:
                ChannelSetting::PrismWavetable(PrismWavetableSpec {
                    file: Some(file), ..
                }),
            ..
        } => Some(file),
        Command::SetChannel {
            setting:
                ChannelSetting::AtlasLayer(AtlasLayerSpec {
                    patch: Some(AtlasPatchSpec::File { path, .. }),
                    ..
                }),
            ..
        } => Some(path),
        _ => None,
    }
}

/// The file an analysis or chop reads, if it names one.
fn source_file(source: &AudioSourceSpec) -> Option<&Path> {
    match source {
        AudioSourceSpec::File { path } => Some(path),
        AudioSourceSpec::Clip { .. } | AudioSourceSpec::Channel { .. } => None,
    }
}

/// Checks every path in a request. `config` is read only when a sample appears.
pub fn check_request(
    payload: &RequestPayload,
    config: impl FnOnce() -> Result<LibraryConfig, ToolError>,
) -> Result<(), ToolError> {
    let midi: Vec<&Path> = match payload {
        RequestPayload::Command(command) => command_midi(command).into_iter().collect(),
        RequestPayload::Batch { commands, .. } => {
            commands.iter().filter_map(command_midi).collect()
        }
        _ => Vec::new(),
    };
    for path in midi {
        check_midi_file(path)?;
    }
    let presets: Vec<&Path> = match payload {
        RequestPayload::Command(command) => command_presets(command).into_iter().collect(),
        RequestPayload::Batch { commands, .. } => {
            commands.iter().filter_map(command_presets).collect()
        }
        _ => Vec::new(),
    };
    for path in presets {
        check_absolute(path)?;
    }
    let samples: Vec<&Path> = match payload {
        RequestPayload::Command(command) => command_samples(command).into_iter().collect(),
        RequestPayload::Batch { commands, .. } => {
            commands.iter().filter_map(command_samples).collect()
        }
        RequestPayload::Session(SessionCommand::Open { path }) => {
            return check_project_file(path);
        }
        RequestPayload::Session(SessionCommand::Save { path: Some(path) }) => {
            return check_output(path, PROJECT_EXTENSION);
        }
        RequestPayload::Session(SessionCommand::Render(spec)) => {
            return check_render_output(&spec.path);
        }
        RequestPayload::Session(SessionCommand::RenderStems(spec)) => {
            return check_folder(&spec.dir);
        }
        RequestPayload::Session(SessionCommand::Consolidate(ConsolidateSpec { dir, .. }))
        | RequestPayload::Session(SessionCommand::BouncePattern(BouncePatternSpec {
            dir, ..
        }))
        | RequestPayload::Session(SessionCommand::Resample(ResampleSpec { dir, .. })) => {
            return dir.as_deref().map_or(Ok(()), check_absolute);
        }
        RequestPayload::Session(SessionCommand::ExportMidi { path, .. }) => {
            return check_output(path, MIDI_EXTENSION);
        }
        RequestPayload::Session(SessionCommand::ExportPackage { path }) => {
            return check_output(path, PACKAGE_EXTENSION);
        }
        RequestPayload::Session(SessionCommand::OpenPackage { path, dir }) => {
            return check_package(path, dir.as_deref());
        }
        RequestPayload::Session(SessionCommand::ImportFlp { path, .. }) => {
            return check_flp_file(path);
        }
        RequestPayload::Live(LiveCommand::OpenAudioEditor { path }) => vec![path.as_path()],
        RequestPayload::Session(SessionCommand::EditAudioFile(spec)) => {
            if let Some(output) = &spec.output {
                check_output(output, RENDER_EXTENSION)?;
            }
            // Without a source the project's own file is read.
            spec.source.iter().map(PathBuf::as_path).collect()
        }
        RequestPayload::Session(
            SessionCommand::AnalyzeAudio(AnalyzeAudioSpec { source, .. })
            | SessionCommand::AudioToMidi(AudioToMidiSpec { source, .. })
            | SessionCommand::ChopAudio(ChopAudioSpec { source, .. }),
        ) => source_file(source).into_iter().collect(),
        RequestPayload::Live(LiveCommand::OpenPitchEditor {
            path: Some(path), ..
        }) => vec![path.as_path()],
        RequestPayload::Session(SessionCommand::EditPitch { spec }) => {
            if let Some(dir) = &spec.dir {
                check_absolute(dir)?;
            }
            spec.source.as_deref().into_iter().collect()
        }
        RequestPayload::Session(SessionCommand::SaveTemplate { name }) => {
            return Ok(studio_project::check_template_name(name)?);
        }
        _ => Vec::new(),
    };
    if samples.is_empty() {
        return Ok(());
    }
    let config = config()?;
    for sample in samples {
        check_in_library(sample, &config)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]

    use studio_library::{LibraryFolder, LibraryFolderId};

    use super::*;

    #[test]
    fn output_rules() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check_output(&dir.path().join("a.wav"), RENDER_EXTENSION).is_ok());
        assert!(check_output(&dir.path().join("a.mp3"), RENDER_EXTENSION).is_err());
        assert!(check_output(Path::new("a.wav"), RENDER_EXTENSION).is_err());
        assert!(check_output(&dir.path().join("x/a.osp"), PROJECT_EXTENSION).is_err());
        assert!(check_render_output(&dir.path().join("a.flac")).is_ok());
        assert!(check_render_output(&dir.path().join("a.aiff")).is_err());
        assert!(check_render_output(Path::new("a.mp3")).is_err());
        assert!(check_folder(dir.path()).is_ok());
        assert!(check_folder(&dir.path().join("missing")).is_err());
        assert!(check_output(&dir.path().join("a.mid"), MIDI_EXTENSION).is_ok());
        assert!(check_output(&dir.path().join("a.wav"), MIDI_EXTENSION).is_err());
    }

    #[test]
    fn midi_import_rule() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song.mid");
        std::fs::write(&file, b"x").unwrap();
        assert!(check_midi_file(&file).is_ok());
        assert!(check_midi_file(&dir.path().join("none.mid")).is_err());
        assert!(check_midi_file(Path::new("song.mid")).is_err());
        let wav = dir.path().join("song.wav");
        std::fs::write(&wav, b"x").unwrap();
        assert!(check_midi_file(&wav).is_err());
    }

    #[test]
    fn shares_and_devices_are_refused_before_any_lookup() {
        let shares = [
            r"\\server\share\song.osp",
            r"\\?\UNC\server\share\song.osp",
            r"\\.\pipe\song.osp",
            r"\\?\GLOBALROOT\Device\song.osp",
        ];
        for share in shares {
            let path = Path::new(share);
            let error = check_project_file(path).unwrap_err().to_string();
            if cfg!(windows) {
                assert!(error.contains("not a network share"), "{share}: {error}");
            } else {
                assert!(error.contains("absolute"), "{share}: {error}");
            }
            assert!(check_in_library(path, &LibraryConfig::default()).is_err());
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(check_absolute(dir.path()).is_ok());
        if cfg!(windows) {
            assert!(check_absolute(Path::new(r"\\?\C:\song.osp")).is_ok());
        }
    }

    #[test]
    fn preset_files_must_be_local_absolute_paths() {
        let load = |path: &str| {
            RequestPayload::Command(Command::LoadPreset {
                owner: studio_control::ProcessorOwner::Channel {
                    channel: studio_core::ChannelId(1),
                },
                preset: PresetSpec::File { path: path.into() },
            })
        };
        let no_library = || Ok(LibraryConfig::default());
        assert!(check_request(&load("song.ospreset"), no_library).is_err());
        assert!(check_request(&load(r"\\server\share\a.ospreset"), no_library).is_err());
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("a.ospreset");
        assert!(check_request(&load(&local.display().to_string()), no_library).is_ok());
    }

    #[test]
    fn library_rule_canonicalizes() {
        let dir = tempfile::tempdir().unwrap();
        let inside = dir.path().join("kick.wav");
        std::fs::write(&inside, b"x").unwrap();
        let other = tempfile::tempdir().unwrap();
        let outside = other.path().join("snare.wav");
        std::fs::write(&outside, b"x").unwrap();
        let config = LibraryConfig {
            folders: vec![LibraryFolder {
                id: LibraryFolderId(1),
                path: dir.path().to_path_buf(),
                display_name: "Lib".into(),
            }],
        };
        assert!(check_in_library(&inside, &config).is_ok());
        assert!(check_in_library(&outside, &config).is_err());
        assert!(check_in_library(&inside, &LibraryConfig::default()).is_err());
    }
}
