//! Browser tags of factory presets, from their palette rows.

use super::palette::{genres_of, tags_of};

/// The tags of a factory preset: its sound role, then the genres it suits.
/// Empty for presets without a palette row.
pub fn factory_tags(id: &str) -> Vec<String> {
    let role = tags_of(id).map(|tags| tags.role.as_str().to_owned());
    role.into_iter()
        .chain(genres_of(id).iter().map(|genre| genre.as_str().to_owned()))
        .collect()
}
