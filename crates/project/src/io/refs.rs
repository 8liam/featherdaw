//! Every file a project points at: the sample list plus the paths that
//! built-in processors keep in their blobs. `pack:/` references are skipped,
//! since they resolve against the installed packs, not the project folder.

use std::path::{Path, PathBuf};

use studio_core::{ChannelKind, Project};
use studio_library::packs;
use studio_plugin::builtin::{
    ATLAS_ID, AtlasPatch, AtlasState, CONVOLVER_ID, FILAMENT_ID, GRAIN_ID, ImpulseSettings,
    PADS_ID, PRISM_ID, PadKit, PrismWavetables, SAMPLER_ID, SLICER_ID, SlicerLoop, WAVETABLE_ID,
};
use studio_plugin::{ProcessorConfig, StateBlob};

/// What a referenced file is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    /// Audio played by a channel, clip, slicer or pad, a wavetable source or
    /// a file Filament resynthesizes, which may be a picture.
    Audio,
    /// A convolver impulse response.
    Impulse,
    /// An Atlas SFZ or SF2 patch.
    Patch,
}

/// Calls `map` with every file the project points at. A returned path
/// replaces the old one; blobs are rewritten only when a path changed.
pub(crate) fn map_file_refs(
    project: &mut Project,
    mut map: impl FnMut(&Path, FileKind) -> Option<PathBuf>,
) {
    let mut visit = |path: &Path, kind: FileKind| {
        if packs::relative_reference(path).is_some() || path.as_os_str().is_empty() {
            return None;
        }
        map(path, kind)
    };
    for sample in &mut project.samples {
        if let Some(path) = visit(&sample.path, FileKind::Audio) {
            sample.path = path;
        }
    }
    for channel in &mut project.channels {
        if let ChannelKind::Instrument { processor } = &mut channel.kind {
            map_processor(processor, &mut visit);
        }
    }
    for track in &mut project.mixer.tracks {
        for slot in &mut track.effects {
            map_processor(&mut slot.processor, &mut visit);
        }
    }
}

type Visit<'a> = dyn FnMut(&Path, FileKind) -> Option<PathBuf> + 'a;

fn map_processor(processor: &mut ProcessorConfig, visit: &mut Visit<'_>) {
    if let Some(chain) = &mut processor.state.chain {
        for (_, node) in chain.processors_mut() {
            map_processor(node, visit);
        }
    }
    let blob = &processor.state.blob;
    let rewritten = match processor.processor.as_str() {
        SAMPLER_ID | GRAIN_ID | FILAMENT_ID => map_text(blob, visit),
        PRISM_ID | WAVETABLE_ID => map_wavetables(blob, visit),
        CONVOLVER_ID => map_impulse(blob, visit),
        ATLAS_ID => map_atlas(blob, visit),
        SLICER_ID => map_slicer(blob, visit),
        PADS_ID => map_pads(blob, visit),
        _ => None,
    };
    if let Some(blob) = rewritten {
        processor.state.blob = blob;
    }
}

fn path_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

fn map_text(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    let text = std::str::from_utf8(&blob.0).ok()?;
    let path = visit(Path::new(text), FileKind::Audio)?;
    Some(StateBlob(path_string(path).into_bytes()))
}

fn map_wavetables(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    let mut tables = PrismWavetables::from_blob(blob).ok()?;
    let shared = tables.a == tables.b;
    let mut changed = false;
    for index in 0..if shared { 1 } else { 2 } {
        let Some(Some(file)) = tables.file_mut(index) else {
            continue;
        };
        if let Some(path) = visit(Path::new(file.as_str()), FileKind::Audio) {
            *file = path_string(path);
            changed = true;
        }
    }
    if shared {
        tables.b.clone_from(&tables.a);
    }
    changed.then(|| tables.to_blob())
}

fn map_impulse(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    let mut settings = ImpulseSettings::from_blob(blob).ok()?;
    let file = settings.file.as_deref()?;
    settings.file = Some(visit(file, FileKind::Impulse)?);
    Some(settings.to_blob())
}

fn map_atlas(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    let mut state = AtlasState::from_blob(blob).ok()?;
    let mut changed = false;
    for layer in &mut state.layers {
        if let Some(AtlasPatch::File { path, .. }) = layer
            && let Some(new) = visit(path, FileKind::Patch)
        {
            *path = new;
            changed = true;
        }
    }
    changed.then(|| state.to_blob())
}

fn map_slicer(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    let mut slicer = SlicerLoop::from_blob(blob)?;
    let path = visit(Path::new(&slicer.path), FileKind::Audio)?;
    slicer.path = path_string(path);
    Some(slicer.blob())
}

fn map_pads(blob: &StateBlob, visit: &mut Visit<'_>) -> Option<StateBlob> {
    if blob.0.is_empty() {
        return None;
    }
    let mut kit = PadKit::from_blob(blob)?;
    let mut changed = false;
    for layer in kit.pads.iter_mut().flat_map(|pad| pad.layers.iter_mut()) {
        if let Some(path) = visit(Path::new(layer.as_str()), FileKind::Audio) {
            *layer = path_string(path);
            changed = true;
        }
    }
    changed.then(|| kit.blob())
}
