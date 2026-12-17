//! The sound palette: which factory instrument presets suit which role in a
//! song, ranked by genre and brightness, plus an insert chain recipe per
//! role. A song planner turns a pick into `load_preset` and its recipe into
//! `add_effect` plus `set_processor_param` commands.

mod config;
#[cfg(test)]
mod tests;
mod types;

pub use types::{FxRecipe, FxStep, Genre, SoundRole, SoundTags};

use config::{
    EFFECT_GENRES, FX_RECIPES, GENRE_FX_RECIPES, GENRE_RANK_FALLOFF, GENRE_WEIGHT,
    NEUTRAL_BRIGHTNESS, TAGS,
};

use super::factory::{FactoryPreset, find_factory_preset};

/// Every palette row.
pub fn sound_tags() -> &'static [SoundTags] {
    TAGS
}

/// The palette row of a factory preset, by stable id.
pub fn tags_of(id: &str) -> Option<&'static SoundTags> {
    TAGS.iter().find(|tags| tags.id == id)
}

/// The genres a factory preset suits, best first: an instrument's palette
/// row, or the effect table for effect presets made for a style. Empty when
/// the preset has none.
pub fn genres_of(id: &str) -> &'static [Genre] {
    tags_of(id).map_or_else(
        || {
            EFFECT_GENRES
                .iter()
                .find(|(effect, _)| *effect == id)
                .map_or(&[][..], |(_, genres)| *genres)
        },
        |tags| tags.genres,
    )
}

/// The insert chain recipe for a role. Every role has one.
pub fn fx_recipe(role: SoundRole) -> Option<&'static FxRecipe> {
    FX_RECIPES.iter().find(|recipe| recipe.role == role)
}

/// The insert chain for a role in a genre: the genre's own chain where it
/// has one, otherwise the role's recipe.
pub fn fx_recipe_for(role: SoundRole, genre: Option<Genre>) -> Option<&'static FxRecipe> {
    genre
        .and_then(|genre| {
            GENRE_FX_RECIPES
                .iter()
                .find(|(owner, recipe)| *owner == genre && recipe.role == role)
                .map(|(_, recipe)| recipe)
        })
        .or_else(|| fx_recipe(role))
}

/// How well a row fits: a genre match counts most, then closeness to the
/// wanted brightness.
fn score(tags: &SoundTags, genre: Option<Genre>, brightness: f32) -> f32 {
    let genre_fit = genre
        .and_then(|genre| tags.genres.iter().position(|tag| *tag == genre))
        .map_or(0.0, |rank| 1.0 - GENRE_RANK_FALLOFF * rank as f32);
    GENRE_WEIGHT * genre_fit + 1.0 - (tags.brightness - brightness).abs()
}

/// Factory presets for `role`, best first. `genre_hint` (such as `"house"`)
/// ranks presets tagged with it ahead; an unknown genre is ignored.
/// `brightness` from 0 (dark) to 1 (bright) breaks ties toward presets
/// close to it.
pub fn palette(
    role: SoundRole,
    genre_hint: Option<&str>,
    brightness: Option<f32>,
) -> Vec<&'static FactoryPreset> {
    ranked(role, genre_hint, brightness)
        .into_iter()
        .map(|(_, preset)| preset)
        .collect()
}

/// `palette` with each preset's palette row.
pub fn ranked(
    role: SoundRole,
    genre_hint: Option<&str>,
    brightness: Option<f32>,
) -> Vec<(&'static SoundTags, &'static FactoryPreset)> {
    let genre = genre_hint.and_then(Genre::parse);
    let brightness = brightness.map_or(NEUTRAL_BRIGHTNESS, |value| value.clamp(0.0, 1.0));
    let mut rows: Vec<_> = TAGS
        .iter()
        .filter(|tags| tags.role == role)
        .filter_map(|tags| find_factory_preset(tags.id).map(|preset| (tags, preset)))
        .collect();
    // Stable sort keeps table order between equal scores.
    rows.sort_by(|(a, _), (b, _)| {
        score(b, genre, brightness).total_cmp(&score(a, genre, brightness))
    });
    rows
}
