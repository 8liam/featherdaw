//! `list_presets`: the factory sound bank, filtered and ranked from the
//! palette tables compiled into the server, plus the user's saved presets
//! and favourites read from the config folder. It needs no app round trip.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

use studio_plugin::{
    FactoryPreset, Genre, SoundRole, SoundTags, factory_entries, factory_tags, fx_recipe_for,
    genres_of, ranked, tags_of,
};
use studio_project::{PresetEntry, factory_preset_key, list_user_presets, load_favourites};

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::error::ToolError;

/// Presets returned when the caller gives no limit.
const DEFAULT_LIMIT: usize = 40;

/// Arguments of `list_presets`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPresetsArgs {
    /// Only presets for this processor id, such as "openstudio.triosc".
    #[serde(default)]
    pub processor: Option<String>,
    /// Only instrument presets for this sound role: kick, snare, clap, hat,
    /// perc, sub_bass, bass, pad, keys, pluck, lead, arp, bell, stab or fx.
    /// With a role, results are ranked best first and the role's insert
    /// effect recipe is returned.
    #[serde(default)]
    pub role: Option<String>,
    /// Any genre_profile genre, such as lofi, jerk or rage. Without a role it
    /// filters; with a role it ranks presets tagged with it first.
    #[serde(default)]
    pub genre: Option<String>,
    /// Wanted brightness, 0 (dark) to 1 (bright); ranks within a role.
    #[serde(default)]
    pub brightness: Option<f32>,
    /// Words that must all appear in the preset id, ignoring case.
    #[serde(default)]
    pub text: Option<String>,
    /// Most presets to return; defaults to 40.
    #[serde(default)]
    pub limit: Option<usize>,
    /// factory (default), user (saved with save_preset) or all.
    #[serde(default)]
    pub source: Option<SourceArg>,
    /// Only starred presets.
    #[serde(default)]
    pub favourites: bool,
    /// Only presets with this tag, such as bass or dark.
    #[serde(default)]
    pub tag: Option<String>,
}

/// Which presets `list_presets` returns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceArg {
    /// The factory bank.
    #[default]
    Factory,
    /// The user's saved presets.
    User,
    /// Both, factory first.
    All,
}

fn names<T: Copy>(all: &[T], name: fn(T) -> &'static str) -> String {
    all.iter()
        .map(|item| name(*item))
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_role(name: &str) -> Result<SoundRole, ToolError> {
    SoundRole::parse(name).ok_or_else(|| {
        ToolError::Arguments(format!(
            "unknown role {name:?}; valid roles: {}",
            names(&SoundRole::ALL, SoundRole::as_str)
        ))
    })
}

fn parse_genre(name: &str) -> Result<Genre, ToolError> {
    Genre::parse(name).ok_or_else(|| {
        ToolError::Arguments(format!(
            "unknown genre {name:?}; valid genres: {}",
            names(&Genre::ALL, Genre::as_str)
        ))
    })
}

fn view(preset: &FactoryPreset, tags: Option<&SoundTags>, favourites: &BTreeSet<String>) -> Value {
    let mut object = Map::new();
    if favourites.contains(&factory_preset_key(&preset.id())) {
        object.insert("favourite".into(), json!(true));
    }
    object.insert("id".into(), json!(preset.id()));
    object.insert("name".into(), json!(preset.name));
    object.insert("processor".into(), json!(preset.processor));
    if let Some(tags) = tags {
        object.insert("role".into(), json!(tags.role));
        object.insert("genres".into(), json!(tags.genres));
        object.insert("brightness".into(), json!(tags.brightness));
        if let Some(key) = tags.key {
            object.insert("key".into(), json!(key));
        }
    } else {
        let genres = genres_of(&preset.id());
        if !genres.is_empty() {
            object.insert("genres".into(), json!(genres));
        }
    }
    Value::Object(object)
}

fn recipe_view(role: SoundRole, genre: Option<Genre>) -> Value {
    let steps: Vec<Value> = fx_recipe_for(role, genre)
        .map(|recipe| recipe.steps)
        .unwrap_or_default()
        .iter()
        .map(|step| {
            let params: Map<String, Value> = step
                .values
                .iter()
                .map(|(name, value)| ((*name).to_owned(), json!(value)))
                .collect();
            json!({"processor": step.processor, "params": params})
        })
        .collect();
    Value::Array(steps)
}

fn matches_text(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word))
}

fn user_view(entry: &PresetEntry) -> Value {
    let mut object = json!({
        "path": entry.path,
        "name": entry.name,
        "processor": entry.processor.as_str(),
        "source": "user",
    });
    if !entry.tags.is_empty() {
        object["tags"] = json!(entry.tags);
    }
    if entry.favourite {
        object["favourite"] = json!(true);
    }
    object
}

fn list(args: ListPresetsArgs) -> ToolResult {
    let role = args.role.as_deref().map(parse_role).transpose()?;
    let genre = args.genre.as_deref().map(parse_genre).transpose()?;
    if let Some(brightness) = args.brightness
        && !(0.0..=1.0).contains(&brightness)
    {
        return Err(ToolError::Arguments(format!(
            "brightness {brightness} is outside 0..=1"
        )));
    }
    let words: Vec<String> = args
        .text
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let source = args.source.unwrap_or_default();
    let tag = args.tag.as_deref().map(|tag| tag.trim().to_lowercase());
    let favourites = load_favourites();
    let keep = |preset: &FactoryPreset| {
        args.processor
            .as_deref()
            .is_none_or(|processor| preset.processor == processor)
            && matches_text(&preset.id(), &words)
            && (!args.favourites || favourites.contains(&factory_preset_key(&preset.id())))
            && tag
                .as_ref()
                .is_none_or(|tag| factory_tags(&preset.id()).contains(tag))
    };
    let mut found: Vec<Value> = match (source, role) {
        (SourceArg::User, _) => Vec::new(),
        (_, Some(role)) => ranked(role, genre.map(Genre::as_str), args.brightness)
            .into_iter()
            .filter(|(_, preset)| keep(preset))
            .map(|(tags, preset)| view(preset, Some(tags), &favourites))
            .collect(),
        (_, None) => factory_entries()
            .filter(|preset| keep(preset))
            .map(|preset| (preset, tags_of(&preset.id())))
            .filter(|(preset, _)| {
                genre.is_none_or(|genre| genres_of(&preset.id()).contains(&genre))
            })
            .map(|(preset, tags)| view(preset, tags, &favourites))
            .collect(),
    };
    // Roles and genres come from the factory palette, so they only filter
    // factory presets.
    if source != SourceArg::Factory && role.is_none() && genre.is_none() {
        found.extend(
            list_user_presets()
                .iter()
                .filter(|entry| {
                    args.processor
                        .as_deref()
                        .is_none_or(|processor| entry.processor.as_str() == processor)
                        && matches_text(&entry.name, &words)
                        && (!args.favourites || entry.favourite)
                        && tag.as_ref().is_none_or(|tag| entry.tags.contains(tag))
                })
                .map(user_view),
        );
    }
    let total = found.len();
    let presets: Vec<Value> = found
        .into_iter()
        .take(args.limit.unwrap_or(DEFAULT_LIMIT))
        .collect();
    let mut result = json!({"presets": presets, "total": total});
    if let Some(role) = role {
        result["fx_chain"] = recipe_view(role, genre);
    }
    Ok(result)
}

/// Registers `list_presets`.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<ListPresetsArgs, _>(
        "list_presets",
        "Presets (ready-made sounds) for load_preset: factory ones by stable id; with source \
         user or all, the user's saved ones by path, with tags. Starred ones carry favourite; \
         favourites keeps only those, tag filters by tag. Filter by \
         processor, role (kick, snare, clap, hat, perc, sub_bass, bass, pad, keys, pluck, lead, \
         arp, bell, stab, fx), genre (any genre_profile \
         genre, such as trap, jerk or jersey_club) and text. Instrument presets carry role, genres, brightness (0 dark to 1 \
         bright) and, for kit instruments, the key that plays the role; effect presets made for a style \
         carry genres. With a role the list is \
         ranked best first and fx_chain gives the recommended insert effects, tuned to the genre \
         where it has its own chain: add_effect each \
         processor, then set_processor_param each named parameter (ids from \
         get_processor_params). total counts matches before limit.",
        Effect::Read,
        |_studio, args| list(args),
    );
}
