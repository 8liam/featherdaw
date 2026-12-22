//! The tool table: names, descriptions, schemas and handlers.

use std::borrow::Cow;
use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::locate::mismatch;
use crate::backend::Studio;
use crate::config::{SIMILAR_TOOL_DISTANCE_DIVISOR, SIMILAR_TOOLS_SHOWN};
use crate::error::ToolError;

/// What a handler returns: JSON shown to the client.
pub type ToolResult = Result<Value, ToolError>;

type Handler = Box<dyn Fn(&mut Studio, Value) -> ToolResult + Send + Sync>;

/// How a tool touches the project, sent to clients as annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads only.
    Read,
    /// Adds or changes things; undoable.
    Edit,
    /// Deletes things or replaces the project.
    Destructive,
}

/// One registered tool.
pub struct ToolEntry {
    /// MCP tool definition.
    pub tool: Tool,
    handler: Handler,
}

/// Every tool the server offers.
#[derive(Default)]
pub struct ToolRegistry {
    entries: Vec<ToolEntry>,
}

/// The JSON Schema of `T` as an MCP input schema object.
pub fn schema_of<T: JsonSchema>() -> JsonObject {
    let value = serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null);
    object_schema(value)
}

/// Key of a schema's shared definitions.
pub(super) const DEFS_KEY: &str = "$defs";
/// Prefix of a `$ref` into `DEFS_KEY`.
pub(super) const DEFS_REF_PREFIX: &str = "#/$defs/";

/// Collects the definition names that `$ref`s under `value` point at.
fn referenced_defs(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            if let Some(name) = object
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|target| target.strip_prefix(DEFS_REF_PREFIX))
            {
                found.push(name.to_owned());
            }
            object
                .values()
                .for_each(|child| referenced_defs(child, found));
        }
        Value::Array(items) => items.iter().for_each(|child| referenced_defs(child, found)),
        _ => {}
    }
}

/// Keeps only the `$defs` the schema reaches through `$ref`, directly or
/// through other definitions, and drops `$defs` when none are left.
pub fn prune_defs(schema: &mut JsonObject) {
    let Some(Value::Object(mut defs)) = schema.remove(DEFS_KEY) else {
        return;
    };
    let mut pending = Vec::new();
    schema
        .values()
        .for_each(|child| referenced_defs(child, &mut pending));
    let mut kept = JsonObject::new();
    while let Some(name) = pending.pop() {
        if let Some(def) = defs.remove(&name) {
            referenced_defs(&def, &mut pending);
            kept.insert(name, def);
        }
    }
    if !kept.is_empty() {
        schema.insert(DEFS_KEY.into(), Value::Object(kept));
    }
}

/// Schema keywords whose values are data, not schemas.
const DATA_KEYWORDS: [&str; 4] = ["const", "default", "enum", "examples"];
/// Key of a schema's description text.
const DESCRIPTION_KEY: &str = "description";

/// Removes description text from every schema under `value`, leaving the
/// rest of each schema as it was.
fn strip_descriptions(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if object.get(DESCRIPTION_KEY).is_some_and(Value::is_string) {
                object.remove(DESCRIPTION_KEY);
            }
            object
                .iter_mut()
                .filter(|(key, _)| !DATA_KEYWORDS.contains(&key.as_str()))
                .for_each(|(_, child)| strip_descriptions(child));
        }
        Value::Array(items) => items.iter_mut().for_each(strip_descriptions),
        _ => {}
    }
}

/// Removes the descriptions inside a schema's `$defs`, keeping those of its
/// own properties. For tools that take other tools' arguments, such as
/// `apply_batch`, whose own schemas already describe each field.
pub fn strip_def_descriptions(schema: &mut JsonObject) {
    if let Some(defs) = schema.get_mut(DEFS_KEY) {
        strip_descriptions(defs);
    }
}

/// Replaces the shared definition `name`, for a tool whose client passes the
/// value back as another tool returned it. Call before registration, which
/// drops the definitions this leaves unused.
pub fn replace_def(schema: &mut JsonObject, name: &str, with: Value) {
    if let Some(def) = schema.get_mut(DEFS_KEY).and_then(|defs| defs.get_mut(name)) {
        *def = with;
    }
}

/// Key of a schema's `format`.
const FORMAT_KEY: &str = "format";
/// Key of a schema's default value.
const DEFAULT_KEY: &str = "default";

/// Key of a schema's exclusive alternatives.
const ONE_OF_KEY: &str = "oneOf";

/// The constants of `variants` when each is only `{type: string, const}`,
/// with no description to lose.
fn string_constants(variants: &Value) -> Option<Vec<Value>> {
    variants
        .as_array()?
        .iter()
        .map(|variant| {
            let variant = variant.as_object()?;
            let constant = variant.get("const")?;
            let bare = variant.len() == 2
                && variant.get("type").and_then(Value::as_str) == Some("string")
                && constant.is_string();
            bare.then(|| constant.clone())
        })
        .collect()
}

/// Shortens a schema without changing what it accepts:
///
/// - drops `format`, which holds Rust number widths (`uint32`, `float`) that
///   JSON Schema does not define; `type`, `minimum` and `maximum` stay
/// - drops `default: null`, which an optional field already means
/// - turns a `oneOf` of bare string constants into one `enum`
pub fn compact_schema(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if object.get(FORMAT_KEY).is_some_and(Value::is_string) {
                object.remove(FORMAT_KEY);
            }
            if object.get(DEFAULT_KEY).is_some_and(Value::is_null) {
                object.remove(DEFAULT_KEY);
            }
            if let Some(names) = object.get(ONE_OF_KEY).and_then(string_constants) {
                object.remove(ONE_OF_KEY);
                object.insert("type".into(), Value::String("string".into()));
                object.insert("enum".into(), Value::Array(names));
            }
            object
                .iter_mut()
                .filter(|(key, _)| !DATA_KEYWORDS.contains(&key.as_str()))
                .for_each(|(_, child)| compact_schema(child));
        }
        Value::Array(items) => items.iter_mut().for_each(compact_schema),
        _ => {}
    }
}

/// Makes sure a schema is an object schema, as MCP requires.
pub fn object_schema(value: Value) -> JsonObject {
    let mut object = match value {
        Value::Object(object) => object,
        _ => JsonObject::new(),
    };
    object.remove("$schema");
    object.remove("title");
    // The struct doc, such as "Arguments of `x`": the tool describes itself.
    object.remove(DESCRIPTION_KEY);
    object
        .entry("type")
        .or_insert_with(|| Value::String("object".into()));
    object
}

/// Schema of a tool without arguments.
pub fn empty_schema() -> JsonObject {
    let mut object = JsonObject::new();
    object.insert("type".into(), Value::String("object".into()));
    object.insert("properties".into(), Value::Object(JsonObject::new()));
    object.insert("additionalProperties".into(), Value::Bool(false));
    object
}

fn annotations(effect: Effect) -> ToolAnnotations {
    let base = ToolAnnotations::new().open_world(false);
    match effect {
        Effect::Read => base.read_only(true),
        Effect::Edit => base.read_only(false).destructive(false),
        Effect::Destructive => base.read_only(false).destructive(true),
    }
}

/// Parses tool arguments; a missing argument object reads as `{}`.
pub fn parse<A: DeserializeOwned>(args: Value) -> Result<A, ToolError> {
    let args = if args.is_null() {
        Value::Object(JsonObject::new())
    } else {
        args
    };
    serde_json::from_value(args).map_err(|error| ToolError::Schema(error.to_string()))
}

impl ToolRegistry {
    /// Adds a tool with a raw schema and a handler over raw JSON arguments.
    pub fn add_raw(
        &mut self,
        name: &'static str,
        description: impl Into<Cow<'static, str>>,
        mut schema: JsonObject,
        effect: Effect,
        handler: impl Fn(&mut Studio, Value) -> ToolResult + Send + Sync + 'static,
    ) {
        debug_assert!(self.get(name).is_none(), "duplicate tool {name}");
        prune_defs(&mut schema);
        schema.values_mut().for_each(compact_schema);
        let tool =
            Tool::new(name, description, Arc::new(schema)).with_annotations(annotations(effect));
        self.entries.push(ToolEntry {
            tool,
            handler: Box::new(handler),
        });
    }

    /// Adds a tool whose arguments are the typed struct `A`.
    pub fn add<A, F>(
        &mut self,
        name: &'static str,
        description: impl Into<Cow<'static, str>>,
        effect: Effect,
        handler: F,
    ) where
        A: DeserializeOwned + JsonSchema,
        F: Fn(&mut Studio, A) -> ToolResult + Send + Sync + 'static,
    {
        self.add_raw(
            name,
            description,
            schema_of::<A>(),
            effect,
            move |studio, args| handler(studio, parse(args)?),
        );
    }

    /// Adds a tool without arguments.
    pub fn add_plain(
        &mut self,
        name: &'static str,
        description: impl Into<Cow<'static, str>>,
        effect: Effect,
        handler: impl Fn(&mut Studio) -> ToolResult + Send + Sync + 'static,
    ) {
        self.add_raw(
            name,
            description,
            empty_schema(),
            effect,
            move |studio, _| handler(studio),
        );
    }

    /// Tool definitions in registration order.
    pub fn tools(&self) -> Vec<Tool> {
        self.entries
            .iter()
            .map(|entry| entry.tool.clone())
            .collect()
    }

    /// Tool names in registration order.
    pub fn names(&self) -> Vec<&str> {
        self.entries
            .iter()
            .map(|entry| entry.tool.name.as_ref())
            .collect()
    }

    fn get(&self, name: &str) -> Option<&ToolEntry> {
        self.entries.iter().find(|entry| entry.tool.name == name)
    }

    /// Runs tool `name` with `args`. Argument errors name the tool. One that
    /// breaks the input schema also names the place and points at the
    /// schema; an unknown name lists similar tool names.
    pub fn call(&self, studio: &mut Studio, name: &str, args: Value) -> ToolResult {
        let entry = self.get(name).ok_or_else(|| self.unknown(name))?;
        (entry.handler)(studio, args.clone()).map_err(|error| match error {
            ToolError::Schema(message) => {
                let place = mismatch(&entry.tool.input_schema, &args)
                    .map(|path| format!(" (at {path})"))
                    .unwrap_or_default();
                ToolError::Schema(format!(
                    "{name}: {message}{place}. Check the field names, types and ranges in the {name} input schema"
                ))
            }
            ToolError::Arguments(message) => ToolError::Arguments(format!("{name}: {message}")),
            other => other,
        })
    }

    fn unknown(&self, name: &str) -> ToolError {
        let mut ranked: Vec<(usize, &str)> = self
            .names()
            .into_iter()
            .map(|tool| (edit_distance(name, tool), tool))
            .filter(|&(distance, tool)| {
                distance <= name.len() / SIMILAR_TOOL_DISTANCE_DIVISOR
                    || tool.contains(name)
                    || name.contains(tool)
            })
            .collect();
        ranked.sort_unstable();
        let similar: Vec<&str> = ranked
            .into_iter()
            .take(SIMILAR_TOOLS_SHOWN)
            .map(|(_, tool)| tool)
            .collect();
        let hint = if similar.is_empty() {
            "see tools/list for every tool".to_owned()
        } else {
            format!("did you mean {}", similar.join(", "))
        };
        ToolError::Arguments(format!("unknown tool {name:?}; {hint}"))
    }
}

/// Levenshtein distance over bytes; tool names are ASCII.
fn edit_distance(a: &str, b: &str) -> usize {
    let b = b.as_bytes();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, &left) in a.as_bytes().iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &right) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(left != right));
            diagonal = above;
        }
    }
    row[b.len()]
}
