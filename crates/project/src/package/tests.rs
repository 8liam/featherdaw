#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use studio_core::{Channel, ChannelKind, EffectSlot, Project, SampleRef};
use studio_plugin::builtin::{
    ATLAS_ID, AtlasPatch, AtlasState, CONVOLVER_ID, FILAMENT_ID, GRAIN_ID, ImpulseSettings,
    PRISM_ID, PrismWavetables, SAMPLER_ID, WAVETABLE_ID, WEAVE_ID,
};
use studio_plugin::{ProcessorConfig, ProcessorId, StateBlob};
use zip::ZipArchive;
use zip::write::{SimpleFileOptions, ZipWriter};

use super::*;
use crate::ProjectError;
use crate::io::refs::map_file_refs;
use crate::load_project;

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn processor(id: &str, blob: StateBlob) -> ProcessorConfig {
    let mut config = ProcessorConfig::new(ProcessorId::new(id));
    config.state.blob = blob;
    config
}

/// Every file path the project points at.
fn refs(project: &Project) -> Vec<PathBuf> {
    let mut project = project.clone();
    let mut paths = Vec::new();
    map_file_refs(&mut project, |path, _| {
        paths.push(path.to_path_buf());
        None
    });
    paths
}

/// A project using two samples with one file name, a Sampler blob that
/// shares a file with the sample list, a convolver impulse, an SFZ patch
/// whose samples sit in and beside its folder, and a missing file.
fn project(root: &Path) -> (Project, PathBuf) {
    let kick = root.join("lib/kick.wav");
    let other_kick = root.join("lib/sub/kick.wav");
    let impulse = root.join("irs/hall.wav");
    let sfz = root.join("patches/piano/piano.sfz");
    let missing = root.join("lib/gone.wav");
    write(&kick, b"kick");
    write(&other_kick, b"other kick");
    write(&impulse, b"hall");
    write(
        &sfz,
        b"<region> sample=samples/c4.wav\n<region> sample=../shared/pad.wav\n",
    );
    write(&root.join("patches/piano/samples/c4.wav"), b"c4");
    write(&root.join("patches/shared/pad.wav"), b"pad");

    let mut project = Project::new_default();
    for path in [&kick, &other_kick, &missing] {
        let id = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id,
            path: path.clone(),
            relative_path: None,
        });
    }
    let sampler = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        sampler,
        "Sampler",
        processor(
            SAMPLER_ID,
            StateBlob(kick.to_string_lossy().into_owned().into_bytes()),
        ),
    ));
    let picture = root.join("lib/ridge.png");
    write(&picture, b"ridge");
    let filament = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        filament,
        "Filament",
        processor(
            FILAMENT_ID,
            StateBlob(picture.to_string_lossy().into_owned().into_bytes()),
        ),
    ));
    let grains = root.join("lib/grains.wav");
    write(&grains, b"grains");
    let grain = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        grain,
        "Grain Cloud",
        processor(
            GRAIN_ID,
            StateBlob(grains.to_string_lossy().into_owned().into_bytes()),
        ),
    ));
    let mut atlas = AtlasState::default();
    atlas.layers[1] = Some(AtlasPatch::File {
        path: sfz,
        preset: 0,
    });
    let atlas_channel = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        atlas_channel,
        "Atlas",
        processor(ATLAS_ID, atlas.to_blob()),
    ));
    let settings = ImpulseSettings {
        file: Some(impulse),
        ..ImpulseSettings::default()
    };
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[1].effects.push(EffectSlot::new(
        slot,
        processor(CONVOLVER_ID, settings.to_blob()),
    ));
    (project, missing)
}

fn entry_names(path: &Path) -> Vec<String> {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|index| {
            archive
                .by_index(index)
                .unwrap()
                .name()
                .unwrap()
                .into_owned()
        })
        .collect()
}

fn packaged_project(path: &Path, name: &str) -> Project {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn package_bundles_files_and_reopens_from_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    // Loaded paths are canonical without the Windows verbatim prefix.
    #[cfg(windows)]
    let root = dunce::canonicalize(dir.path()).unwrap();
    #[cfg(not(windows))]
    let root = dir.path().canonicalize().unwrap();
    let (project, missing) = project(&root);
    fs::create_dir_all(root.join("out")).unwrap();
    let zip = root.join("out/song.zip");

    let report = export_package(&project, &zip).unwrap();
    assert_eq!(report.missing, std::slice::from_ref(&missing));
    let mut names = entry_names(&zip);
    names.sort();
    assert_eq!(
        names,
        [
            "impulses/hall.wav",
            "patches/piano/piano/piano.sfz",
            "patches/piano/piano/samples/c4.wav",
            "patches/piano/shared/pad.wav",
            "samples/grains.wav",
            "samples/kick (2).wav",
            "samples/kick.wav",
            "samples/ridge.png",
            "song.osp",
        ]
    );
    assert_eq!(report.files, names.len() - 1);

    // Inside the zip every bundled path is relative; the missing file keeps
    // its old path.
    let packaged = packaged_project(&zip, "song.osp");
    let paths = refs(&packaged);
    assert_eq!(paths.len(), 8, "{paths:?}");
    for path in &paths {
        assert!(path.is_relative() || *path == missing, "{}", path.display());
    }
    assert_eq!(
        packaged.samples[1].relative_path.as_deref(),
        Some(Path::new("samples/kick (2).wav"))
    );

    // Move the originals away, so only the package can supply the files.
    fs::rename(root.join("lib"), root.join("moved-lib")).unwrap();
    fs::rename(root.join("patches"), root.join("moved-patches")).unwrap();
    fs::rename(root.join("irs"), root.join("moved-irs")).unwrap();
    let folder = root.join("unpacked");
    let osp = unpack_package(&zip, &folder).unwrap();
    assert_eq!(osp, folder.join("song.osp"));
    let loaded = load_project(&osp).unwrap();
    assert_eq!(loaded.missing_samples, [project.samples[2].id]);
    for path in refs(&loaded.project) {
        if path == missing {
            continue;
        }
        assert!(path.starts_with(&folder), "{}", path.display());
        assert!(path.is_file(), "{}", path.display());
    }
    let ChannelKind::Instrument { processor } = &loaded.project.channels.last().unwrap().kind
    else {
        panic!("Atlas channel expected");
    };
    let atlas = AtlasState::from_blob(&processor.state.blob).unwrap();
    let Some(AtlasPatch::File { path, .. }) = &atlas.layers[1] else {
        panic!("file patch expected");
    };
    let samples = studio_plugin::builtin::sfz_sample_files(path).unwrap();
    assert!(samples.iter().all(|sample| sample.is_file()), "{samples:?}");
    assert_eq!(fs::read(&samples[1]).unwrap(), b"pad");
}

#[test]
fn package_leaves_pack_references_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::new_default();
    let id = project.allocate_sample_id();
    project.samples.push(SampleRef {
        id,
        path: PathBuf::from("pack:/Drums/Kicks/Kick - Deep.wav"),
        relative_path: None,
    });
    let zip = dir.path().join("pack.zip");
    let report = export_package(&project, &zip).unwrap();
    assert_eq!(report.files, 0);
    assert!(report.missing.is_empty());
    let packaged = packaged_project(&zip, "pack.osp");
    assert_eq!(packaged.samples, project.samples);
}

/// A zip holding a project file plus one crafted entry.
fn crafted(path: &Path, craft: impl FnOnce(&mut ZipWriter<File>)) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default();
    zip.start_file("p.osp", options).unwrap();
    zip.write_all(b"{}").unwrap();
    craft(&mut zip);
    zip.finish().unwrap();
}

fn refused(path: &Path, folder: &Path) -> &'static str {
    match unpack_package(path, folder) {
        Err(ProjectError::Package { reason, .. }) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

type Craft = dyn FnOnce(&mut ZipWriter<File>);

#[test]
fn unpack_refuses_entries_that_escape_and_links() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let cases: [(&str, Box<Craft>); 4] = [
        (
            "parent",
            Box::new(|zip| {
                zip.start_file("../evil.txt", SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"evil").unwrap();
            }),
        ),
        (
            "nested-parent",
            Box::new(|zip| {
                zip.start_file("samples/../../evil.txt", SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"evil").unwrap();
            }),
        ),
        (
            "absolute",
            Box::new(|zip| {
                zip.start_file("/tmp/evil.txt", SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"evil").unwrap();
            }),
        ),
        (
            "link",
            Box::new(|zip| {
                zip.add_symlink("samples/link", "/etc/passwd", SimpleFileOptions::default())
                    .unwrap();
            }),
        ),
    ];
    for (name, craft) in cases {
        let zip = root.join(format!("{name}.zip"));
        crafted(&zip, craft);
        let folder = root.join(format!("{name}-out"));
        let reason = refused(&zip, &folder);
        assert!(!reason.is_empty());
        assert!(!folder.exists(), "{name}: nothing may be written");
    }
    assert!(!root.join("evil.txt").exists());
}

#[test]
fn unpack_needs_one_project_and_an_empty_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let none = root.join("none.zip");
    {
        let mut zip = ZipWriter::new(File::create(&none).unwrap());
        zip.start_file("sub/p.osp", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"{}").unwrap();
        zip.finish().unwrap();
    }
    assert!(refused(&none, &root.join("a")).contains("no .osp"));
    let two = root.join("two.zip");
    crafted(&two, |zip| {
        zip.start_file("q.osp", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"{}").unwrap();
    });
    assert!(refused(&two, &root.join("b")).contains("more than one"));

    let good = root.join("good.zip");
    crafted(&good, |_| {});
    let busy = root.join("busy");
    write(&busy.join("keep.txt"), b"keep");
    assert!(refused(&good, &busy).contains("not empty"));
    assert_eq!(fs::read(busy.join("keep.txt")).unwrap(), b"keep");
    let empty = root.join("empty");
    fs::create_dir(&empty).unwrap();
    assert_eq!(unpack_package(&good, &empty).unwrap(), empty.join("p.osp"));
}

#[test]
fn wavetable_refs_cover_each_oscillator() {
    let mut project = Project::new_default();
    let tables = PrismWavetables {
        a: Some("/lib/a.wav".to_owned()),
        b: Some("/lib/b.wav".to_owned()),
    };
    let id = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        id,
        "Prism",
        processor(PRISM_ID, tables.to_blob()),
    ));
    let shared = project.allocate_channel_id();
    project.channels.push(Channel::instrument(
        shared,
        "Wavetable shared",
        processor(WAVETABLE_ID, StateBlob(b"/lib/shared.wav".to_vec())),
    ));
    assert_eq!(
        refs(&project),
        [
            PathBuf::from("/lib/a.wav"),
            PathBuf::from("/lib/b.wav"),
            PathBuf::from("/lib/shared.wav"),
        ]
    );
    map_file_refs(&mut project, |path, _| {
        Some(PathBuf::from("/moved").join(path.file_name().unwrap()))
    });
    let blob = |channel: usize| {
        let ChannelKind::Instrument { processor } = &project.channels[channel].kind else {
            panic!("instrument");
        };
        PrismWavetables::from_blob(&processor.state.blob).unwrap()
    };
    // Joined with the platform separator, so `\` on Windows.
    let moved_path = |name: &str| {
        Path::new("/moved")
            .join(name)
            .to_string_lossy()
            .into_owned()
    };
    let count = project.channels.len();
    let moved = blob(count - 2);
    assert_eq!(moved.a, Some(moved_path("a.wav")));
    assert_eq!(moved.b, Some(moved_path("b.wav")));
    let moved = blob(count - 1);
    assert_eq!(moved.a, Some(moved_path("shared.wav")));
    assert_eq!(moved.b, moved.a);
}

#[test]
fn files_of_plugins_inside_a_chain_are_found_and_moved() {
    let mut project = Project::new_default();
    let mut config = ProcessorConfig::new(ProcessorId::new(WEAVE_ID));
    let sampler = processor(SAMPLER_ID, StateBlob(b"/lib/kick.wav".to_vec()));
    let chain = config.state.chain.as_mut().unwrap();
    let node = chain.add_plugin(sampler, [0.0; 2]).unwrap();
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[1]
        .effects
        .push(EffectSlot::new(slot, config));
    assert_eq!(refs(&project), [PathBuf::from("/lib/kick.wav")]);
    map_file_refs(&mut project, |_, _| Some(PathBuf::from("/new/kick.wav")));
    let key = studio_core::ProcessorKey::EffectNode { slot, node };
    assert_eq!(
        project.processor(key).unwrap().state.blob.0,
        b"/new/kick.wav"
    );
}
