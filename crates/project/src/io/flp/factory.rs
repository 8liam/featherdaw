//! FL Studio's own factory content: finding it in an FL install on this
//! computer, and bundled stand-ins for factory samples that are not here.

use std::fs;
use std::path::{Path, PathBuf};

use studio_core::SampleId;
use studio_library::packs;

use super::config::{FACTORY_SAMPLE_STAND_INS, FL_FACTORY_FOLDER, FL_INSTALL_FOLDERS};
use super::types::FlpImport;

/// A sample the project took from FL's factory data that was not found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FactorySample {
    pub id: SampleId,
    /// The channel that plays it, for the warning.
    pub channel: String,
    /// The path as FL saved it.
    pub raw: String,
}

/// The FL installs on this computer, each the folder that holds its
/// factory data folder.
pub(crate) fn install_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for (parent, prefix, inside) in FL_INSTALL_FOLDERS {
        let Ok(entries) = fs::read_dir(parent) else {
            continue;
        };
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
            .map(|entry| entry.path().join(inside))
            .filter(|path| path.is_dir())
            .collect();
        // Newest version first, by name.
        found.sort_by(|a, b| b.cmp(a));
        roots.extend(found);
    }
    roots
}

/// Whether FL saved `raw` relative to its own factory data: it starts with
/// a `%FL...%` placeholder or the factory folder, and names no drive.
pub(crate) fn is_factory(raw: &str) -> bool {
    let unified = raw.replace('\\', "/");
    let Some(first) = unified.split('/').find(|part| !part.is_empty()) else {
        return false;
    };
    first.starts_with('%') || first.eq_ignore_ascii_case(FL_FACTORY_FOLDER)
}

/// Lower-case words of a file name, and each pair of neighbouring words run
/// together, so "Open_Hat" gives "open", "hat" and "openhat".
fn words(name: &str) -> Vec<String> {
    let single: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let pairs = single.windows(2).map(|pair| pair.concat());
    let mut all = single.clone();
    all.extend(pairs);
    all
}

/// The entry of `table` whose word one of `name`'s words starts with.
pub(crate) fn stand_in<'a>(name: &str, table: &[(&str, &'a str)]) -> Option<&'a str> {
    let words = words(name);
    table
        .iter()
        .find(|(word, _)| words.iter().any(|candidate| candidate.starts_with(word)))
        .map(|(_, value)| *value)
}

/// The file name of an FL path, without its extension.
pub(crate) fn file_stem(raw: &str) -> &str {
    let name = raw.rsplit(['\\', '/']).next().unwrap_or(raw);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// Gives each factory sample that is still missing a bundled stand-in of
/// the same kind, and says which. The rest keep a "not found" warning.
pub(crate) fn apply_stand_ins(imported: &mut FlpImport, factory: &[FactorySample]) {
    let root = packs::root();
    for sample in factory {
        if !imported.missing_samples.contains(&sample.id) {
            continue;
        }
        let bundled = root.as_deref().and_then(|root| bundled(root, &sample.raw));
        let channel = &sample.channel;
        let raw = &sample.raw;
        let Some(path) = bundled else {
            imported.warnings.push(format!(
                "Sample for \"{channel}\" not found: {raw}. It comes with FL Studio; put it \
                 beside the .flp or in a library folder."
            ));
            continue;
        };
        let shown = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        if let Some(reference) = imported
            .project
            .samples
            .iter_mut()
            .find(|reference| reference.id == sample.id)
        {
            reference.path = path;
            reference.relative_path = None;
        }
        imported.missing_samples.retain(|id| *id != sample.id);
        imported.warnings.push(format!(
            "Sample for \"{channel}\" comes with FL Studio and is not on this computer: {raw}. \
             It plays FeatherDAW's \"{shown}\" instead."
        ));
    }
}

/// The bundled sample in `root` that stands in for factory sample `raw`.
fn bundled(root: &Path, raw: &str) -> Option<PathBuf> {
    let relative = stand_in(file_stem(raw), FACTORY_SAMPLE_STAND_INS)?;
    Some(root.join(relative)).filter(|path| path.is_file())
}
