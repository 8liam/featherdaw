//! Which presets the editor's preset browser shows: search words and one
//! category chip.

use std::collections::BTreeMap;

use studio_project::{PresetEntry, PresetSource};

/// The category chip picked in the preset browser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum PresetFilter {
    /// Every preset.
    #[default]
    All,
    /// Starred presets.
    Favourites,
    /// Shipped presets.
    Factory,
    /// The user's own.
    User,
    /// Presets with this tag.
    Tag(String),
}

/// Whether `entry` passes `filter` and holds every search word in its name
/// or tags, ignoring case.
pub(crate) fn shows(entry: &PresetEntry, words: &[String], filter: &PresetFilter) -> bool {
    let picked = match filter {
        PresetFilter::All => true,
        PresetFilter::Favourites => entry.favourite,
        PresetFilter::Factory => entry.source == PresetSource::Factory,
        PresetFilter::User => entry.source == PresetSource::User,
        PresetFilter::Tag(tag) => entry.tags.contains(tag),
    };
    let name = entry.name.to_lowercase();
    picked
        && words.iter().all(|word| {
            name.contains(word.as_str()) || entry.tags.iter().any(|tag| tag.contains(word.as_str()))
        })
}

/// Search text split into lower-case words.
pub(crate) fn search_words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// The `most` tags used by the most presets, most used first, then by name.
pub(crate) fn tag_chips(entries: &[PresetEntry], most: usize) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for tag in entries.iter().flat_map(|entry| &entry.tags) {
        *counts.entry(tag.as_str()).or_default() += 1;
    }
    let mut tags: Vec<(&str, usize)> = counts.into_iter().collect();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    tags.into_iter()
        .take(most)
        .map(|(tag, _)| tag.to_owned())
        .collect()
}

/// Tags typed into the save form: comma separated.
pub(crate) fn typed_tags(text: &str) -> Vec<String> {
    text.split(',').map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use studio_plugin::ProcessorId;

    use super::*;

    fn entry(name: &str, source: PresetSource, tags: &[&str], favourite: bool) -> PresetEntry {
        PresetEntry {
            name: name.to_owned(),
            path: PathBuf::from(format!("/{name}.ospreset")),
            source,
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
            favourite,
            processor: ProcessorId::new("openstudio.synth"),
        }
    }

    #[test]
    fn filters_by_chip_and_words() {
        let entries = [
            entry("Warm Pad", PresetSource::Factory, &["pad", "lofi"], false),
            entry("Sub One", PresetSource::Factory, &["sub_bass"], true),
            entry("My Lead", PresetSource::User, &["lead"], false),
        ];
        let names = |words: &str, filter: PresetFilter| -> Vec<&str> {
            let words = search_words(words);
            entries
                .iter()
                .filter(|entry| shows(entry, &words, &filter))
                .map(|entry| entry.name.as_str())
                .collect()
        };
        assert_eq!(names("", PresetFilter::All).len(), 3);
        assert_eq!(names("", PresetFilter::Favourites), ["Sub One"]);
        assert_eq!(names("", PresetFilter::User), ["My Lead"]);
        assert_eq!(names("", PresetFilter::Factory).len(), 2);
        assert_eq!(names("", PresetFilter::Tag("lofi".into())), ["Warm Pad"]);
        assert_eq!(names("WARM pad", PresetFilter::All), ["Warm Pad"]);
        assert_eq!(names("bass", PresetFilter::All), ["Sub One"]);
        assert!(names("pad", PresetFilter::User).is_empty());
    }

    #[test]
    fn chips_put_the_most_used_tags_first() {
        let entries = [
            entry("a", PresetSource::Factory, &["pad", "lofi"], false),
            entry("b", PresetSource::Factory, &["lofi"], false),
            entry("c", PresetSource::User, &["bass"], false),
        ];
        assert_eq!(tag_chips(&entries, 2), ["lofi", "bass"]);
        assert_eq!(typed_tags("dark, wide,"), ["dark", " wide", ""]);
    }
}
