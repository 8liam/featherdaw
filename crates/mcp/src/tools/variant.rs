//! Tools that map one-to-one onto a variant of a control enum. The input
//! schema is that variant's schema without its tag; the arguments get the tag
//! back and deserialize into the enum.

use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::Value;
use studio_control::RequestPayload;

use super::readback;
use super::registry::{Effect, ToolRegistry, object_schema};
use crate::backend::Studio;
use crate::error::ToolError;

/// The schema of the variant of `root` whose `tag` property is `value`, with
/// the tag removed and the root `$defs` copied in so every `$ref` resolves.
/// `ToolRegistry::add_raw` later drops the definitions it does not reach.
pub fn variant_schema(root: &Value, tag: &str, value: &str) -> Option<JsonObject> {
    let variants = root
        .get("oneOf")
        .or_else(|| root.get("anyOf"))?
        .as_array()?;
    let variant = variants.iter().find(|variant| {
        variant
            .pointer(&format!("/properties/{tag}/const"))
            .and_then(Value::as_str)
            == Some(value)
    })?;
    let mut schema = variant.as_object()?.clone();
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.remove(tag);
    }
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        required.retain(|name| name.as_str() != Some(tag));
    }
    schema.remove("description");
    if let Some(defs) = root.get("$defs") {
        schema.insert("$defs".into(), defs.clone());
    }
    Some(object_schema(Value::Object(schema)))
}

/// Adds the tag back and parses the arguments as `T`.
pub fn tagged<T: DeserializeOwned>(args: Value, tag: &str, value: &str) -> Result<T, ToolError> {
    let mut object = match args {
        Value::Object(object) => object,
        Value::Null => JsonObject::new(),
        other => {
            return Err(ToolError::Arguments(format!(
                "expected an object, got {other}"
            )));
        }
    };
    object.insert(tag.into(), Value::String(value.into()));
    serde_json::from_value(Value::Object(object))
        .map_err(|error| ToolError::Arguments(error.to_string()))
}

/// One variant tool: tool name, variant name, description, effect.
pub type VariantSpec = (&'static str, &'static str, &'static str, Effect);

/// Registers one tool per spec. Each call wraps the parsed variant with `wrap`
/// and sends it to the backend.
pub fn add_variants<T>(
    registry: &mut ToolRegistry,
    tag: &'static str,
    specs: &[VariantSpec],
    suffix: &'static str,
    wrap: fn(T) -> RequestPayload,
) where
    T: DeserializeOwned + JsonSchema + 'static,
{
    let root = serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null);
    for &(name, variant, description, effect) in specs {
        let Some(schema) = variant_schema(&root, tag, variant) else {
            tracing::error!(name, variant, "no schema variant; tool left out");
            continue;
        };
        registry.add_raw(
            name,
            format!("{description}{suffix}"),
            schema,
            effect,
            move |studio, args| run(studio, wrap(tagged::<T>(args, tag, variant)?)),
        );
    }
}

/// Sends one request and adds the read-back state of a command or the UI
/// after a navigation.
pub fn run(studio: &mut Studio, payload: RequestPayload) -> Result<Value, ToolError> {
    let command = match &payload {
        RequestPayload::Command(command) => Some(command.clone()),
        _ => None,
    };
    let navigation = match &payload {
        RequestPayload::Live(live) if readback::shows_ui(live) => Some(live.clone()),
        _ => None,
    };
    let prepared = command
        .as_ref()
        .map(|command| readback::prepare(studio, command));
    let response = studio.request(payload)?;
    let mut result = serde_json::to_value(&response)?;
    if let (Some(command), Some(prepared)) = (command, prepared) {
        readback::attach(studio, &command, prepared, &response, &mut result);
    } else {
        readback::attach_audio(studio, &response, &mut result);
    }
    if let Some(live) = navigation {
        readback::attach_ui(studio, &live, &mut result);
    }
    Ok(result)
}
