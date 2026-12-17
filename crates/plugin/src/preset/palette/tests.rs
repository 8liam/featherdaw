#![allow(clippy::panic, reason = "test")]

use std::collections::HashSet;

use super::*;
use crate::preset::factory::factory_entries;
use crate::{ProcessorId, ProcessorKind, Registry};

fn is_instrument(registry: &Registry, processor: &str) -> bool {
    registry
        .get(&ProcessorId::new(processor))
        .is_some_and(|factory| factory.info().kind == ProcessorKind::Instrument)
}

#[test]
fn every_factory_instrument_has_exactly_one_row_and_every_row_a_preset() {
    let registry = Registry::with_builtins();
    let mut seen = HashSet::new();
    for tags in sound_tags() {
        assert!(seen.insert(tags.id), "{} is tagged twice", tags.id);
        let preset = find_factory_preset(tags.id)
            .unwrap_or_else(|| panic!("{} is not a factory preset", tags.id));
        assert!(
            is_instrument(&registry, preset.processor),
            "{} is not an instrument",
            tags.id
        );
        assert!((0.0..=1.0).contains(&tags.brightness), "{}", tags.id);
        assert!(!tags.genres.is_empty(), "{} has no genre", tags.id);
    }
    for entry in factory_entries() {
        if is_instrument(&registry, entry.processor) {
            assert!(tags_of(&entry.id()).is_some(), "{} has no tags", entry.id());
        }
    }
}

/// Effect folders whose every preset is made for a style.
const STYLED_EFFECT_FOLDERS: [&str; 5] = [
    "Effects/Shift/",
    "Effects/Floorline/",
    "Effects/Undertow/",
    "Effects/Grain Haze/",
    "Effects/Dust Deck/",
];

#[test]
fn every_effect_genre_row_names_an_effect_preset() {
    let registry = Registry::with_builtins();
    let mut seen = HashSet::new();
    for (id, genres) in config::EFFECT_GENRES {
        assert!(seen.insert(*id), "{id} is listed twice");
        let preset =
            find_factory_preset(id).unwrap_or_else(|| panic!("{id} is not a factory preset"));
        assert!(!is_instrument(&registry, preset.processor), "{id}");
        assert!(!genres.is_empty(), "{id} has no genre");
        assert_eq!(genres_of(id), *genres);
    }
    for entry in factory_entries() {
        let styled = STYLED_EFFECT_FOLDERS
            .iter()
            .any(|folder| entry.id().starts_with(folder));
        if styled {
            assert!(
                !genres_of(&entry.id()).is_empty(),
                "{} has no genre",
                entry.id()
            );
        }
    }
}

#[test]
fn every_role_has_sounds_and_a_recipe() {
    for role in SoundRole::ALL {
        assert!(!palette(role, None, None).is_empty(), "{role:?} is empty");
        assert!(fx_recipe(role).is_some(), "{role:?} has no recipe");
        assert_eq!(SoundRole::parse(role.as_str()), Some(role));
    }
    for genre in Genre::ALL {
        assert_eq!(Genre::parse(genre.as_str()), Some(genre));
        assert!(
            sound_tags().iter().any(|tags| tags.genres.contains(&genre)),
            "no preset is tagged {genre:?}"
        );
    }
}

#[test]
fn a_genre_hint_ranks_its_sounds_first() {
    for (role, genre) in [
        (SoundRole::Kick, Genre::Techno),
        (SoundRole::SubBass, Genre::Trap),
        (SoundRole::Pad, Genre::Ambient),
        (SoundRole::Keys, Genre::Lofi),
    ] {
        let ranked = ranked(role, Some(genre.as_str()), None);
        assert!(
            ranked[0].0.genres.contains(&genre),
            "{role:?} for {genre:?} starts with {}",
            ranked[0].0.id
        );
    }
    // An unknown genre is ignored rather than emptying the list.
    assert_eq!(
        palette(SoundRole::Lead, Some("polka"), None).len(),
        palette(SoundRole::Lead, None, None).len()
    );
}

#[test]
fn brightness_picks_dark_or_bright_sounds() {
    let dark = ranked(SoundRole::Pad, None, Some(0.0));
    let bright = ranked(SoundRole::Pad, None, Some(1.0));
    assert!(dark[0].0.brightness < bright[0].0.brightness);
    assert!(dark[0].0.brightness <= 0.3, "{}", dark[0].0.id);
    assert!(bright[0].0.brightness >= 0.7, "{}", bright[0].0.id);
}

#[test]
fn recipes_name_real_effect_parameters_in_range() {
    let registry = Registry::with_builtins();
    let genre_recipes = config::GENRE_FX_RECIPES.iter().map(|(_, recipe)| recipe);
    for recipe in SoundRole::ALL
        .into_iter()
        .map(|role| fx_recipe(role).expect("recipe"))
        .chain(genre_recipes)
    {
        let role = recipe.role;
        assert!(!recipe.steps.is_empty(), "{role:?} has an empty chain");
        for step in recipe.steps {
            let factory = registry
                .get(&ProcessorId::new(step.processor))
                .expect("registered");
            assert_eq!(
                factory.info().kind,
                ProcessorKind::Effect,
                "{}",
                step.processor
            );
            let probe = FactoryPreset {
                processor: step.processor,
                folder: "Recipes",
                name: role.as_str(),
                values: step.values,
                sample: None,
            };
            probe
                .build(&registry)
                .unwrap_or_else(|error| panic!("{role:?} recipe: {error}"));
        }
    }
}

#[test]
fn a_genre_chain_replaces_only_its_role() {
    let mut seen = HashSet::new();
    for (genre, recipe) in config::GENRE_FX_RECIPES {
        assert!(
            seen.insert((*genre, recipe.role)),
            "{genre:?} {:?} twice",
            recipe.role
        );
        assert_eq!(fx_recipe_for(recipe.role, Some(*genre)), Some(recipe));
        assert_ne!(
            fx_recipe(recipe.role),
            Some(recipe),
            "{genre:?} {:?}",
            recipe.role
        );
    }
    assert_eq!(
        fx_recipe_for(SoundRole::Kick, Some(Genre::Rage)),
        fx_recipe(SoundRole::Kick)
    );
    assert_eq!(
        fx_recipe_for(SoundRole::Lead, None),
        fx_recipe(SoundRole::Lead)
    );
}

#[test]
fn underground_genres_cover_every_melodic_role() {
    const LEAST: usize = 3;
    for genre in [Genre::Jerk, Genre::Plugg, Genre::Rage] {
        for role in [
            SoundRole::Lead,
            SoundRole::Bell,
            SoundRole::Keys,
            SoundRole::Pad,
            SoundRole::Pluck,
            SoundRole::Bass,
        ] {
            let count = sound_tags()
                .iter()
                .filter(|tags| tags.role == role && tags.genres.contains(&genre))
                .count();
            assert!(count >= LEAST, "{genre:?} {role:?} has {count} presets");
        }
    }
}
