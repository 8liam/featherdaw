//! Finds where tool arguments break their input schema. serde names the bad
//! value but not its place, and tagged enums lose the place altogether.

use rmcp::model::JsonObject;
use serde_json::Value;

use super::registry::{DEFS_KEY, DEFS_REF_PREFIX};

/// The path of the first value in `args` that does not fit `schema`, such as
/// `notes[1].start`. `None` when everything fits as far as this check goes,
/// or when the fault is in the argument object itself.
pub fn mismatch(schema: &JsonObject, args: &Value) -> Option<String> {
    let checker = Checker {
        defs: schema.get(DEFS_KEY),
    };
    checker
        .object(schema, args, "")
        .filter(|path| !path.is_empty())
}

struct Checker<'a> {
    defs: Option<&'a Value>,
}

impl<'a> Checker<'a> {
    /// Follows `$ref`s to the schema they name.
    fn resolve(&self, mut schema: &'a Value) -> &'a Value {
        while let Some(target) = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|target| target.strip_prefix(DEFS_REF_PREFIX))
            .and_then(|name| self.defs?.get(name))
        {
            schema = target;
        }
        schema
    }

    fn value(&self, schema: &'a Value, value: &Value, path: &str) -> Option<String> {
        let schema = self.resolve(schema);
        for key in ["oneOf", "anyOf"] {
            if let Some(Value::Array(variants)) = schema.get(key) {
                return self.union(variants, value, path);
            }
        }
        let object = schema.as_object()?;
        if !fits_type(object, value) {
            return Some(path.to_owned());
        }
        match value {
            Value::Object(_) => self.object(object, value, path),
            Value::Array(items) => {
                let item = object.get("items")?;
                items
                    .iter()
                    .enumerate()
                    .find_map(|(index, value)| self.value(item, value, &format!("{path}[{index}]")))
            }
            _ => None,
        }
    }

    /// Checks the one variant whose type and tag fit. No such variant is a
    /// fault here; several leave the fault unknown.
    fn union(&self, variants: &'a [Value], value: &Value, path: &str) -> Option<String> {
        let mut fitting = variants
            .iter()
            .map(|variant| self.resolve(variant))
            .filter(|variant| {
                variant
                    .as_object()
                    .is_none_or(|variant| fits_type(variant, value) && fits_tag(variant, value))
            });
        match (fitting.next(), fitting.next()) {
            (None, _) => Some(path.to_owned()),
            (Some(variant), None) => self.value(variant, value, path),
            _ => None,
        }
    }

    fn object(&self, schema: &'a JsonObject, value: &Value, path: &str) -> Option<String> {
        let fields = value.as_object()?;
        let properties = schema.get("properties").and_then(Value::as_object)?;
        let inner = fields.iter().find_map(|(name, value)| {
            let at = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            self.value(properties.get(name)?, value, &at)
        });
        inner.or_else(|| {
            let required = schema.get("required").and_then(Value::as_array)?;
            required
                .iter()
                .filter_map(Value::as_str)
                .any(|name| !fields.contains_key(name))
                .then(|| path.to_owned())
        })
    }
}

/// Whether `value` has one of the schema's types and lies in its range.
fn fits_type(schema: &JsonObject, value: &Value) -> bool {
    let fits = |name: &str| match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    };
    let typed = match schema.get("type") {
        Some(Value::String(name)) => fits(name),
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).any(fits),
        _ => true,
    };
    let bound = |key: &str| schema.get(key).and_then(Value::as_f64);
    let known = schema
        .get("enum")
        .and_then(Value::as_array)
        .is_none_or(|choices| choices.contains(value))
        && schema.get("const").is_none_or(|only| only == value);
    typed
        && known
        && value.as_f64().is_none_or(|number| {
            bound("minimum").is_none_or(|min| number >= min)
                && bound("maximum").is_none_or(|max| number <= max)
        })
}

/// Whether every constant property of the variant, its tag, that the value
/// holds has the variant's constant.
fn fits_tag(schema: &JsonObject, value: &Value) -> bool {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return true;
    };
    properties.iter().all(
        |(name, property)| match (property.get("const"), value.get(name)) {
            (Some(tag), Some(value)) => tag == value,
            (Some(_), None) => false,
            (None, _) => true,
        },
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]

    use serde_json::json;

    use super::*;
    use crate::tools::all_tools;

    fn at(tool: &str, args: Value) -> Option<String> {
        let tools = all_tools().tools();
        let tool = tools.iter().find(|entry| entry.name == tool).unwrap();
        mismatch(&tool.input_schema, &args)
    }

    #[test]
    fn names_the_place_of_a_bad_value() {
        let note = json!({"start": 0, "length": 24, "key": 60});
        for (tool, args, path) in [
            (
                "write_notes",
                json!({"pattern": 1, "channel": 1, "notes": [note, {"start": 1.5, "length": 1, "key": 60}]}),
                "notes[1].start",
            ),
            (
                "write_notes",
                json!({"pattern": 1, "channel": 1, "notes": [note, {"start": 0, "key": 60}]}),
                "notes[1]",
            ),
            (
                "write_notes",
                json!({"pattern": 1, "channel": "1", "notes": [note]}),
                "channel",
            ),
            (
                "set_channel",
                json!({"channel": 1, "setting": {"setting": "volume", "value": "loud"}}),
                "setting.value",
            ),
            (
                "set_plan",
                json!({"tracks": [{"path": "/a.wav"}, "/b.wav"]}),
                "tracks[1]",
            ),
            (
                "apply_batch",
                json!({"commands": [{"op": "set_tempo", "bpm": 120}, {"op": "set_tempo", "bpm": "x"}]}),
                "commands[1].bpm",
            ),
        ] {
            assert_eq!(at(tool, args).as_deref(), Some(path), "{tool}");
        }
    }

    #[test]
    fn says_nothing_about_good_or_top_level_faults() {
        assert_eq!(at("set_tempo", json!({"bpm": 120})), None);
        assert_eq!(at("set_tempo", json!({})), None);
        assert_eq!(
            at(
                "load_preset",
                json!({"owner": {"owner": "channel", "channel": 1}, "preset": "Name"})
            ),
            None
        );
    }
}
