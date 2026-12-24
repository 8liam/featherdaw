#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use serde_json::Value;
use studio_control::{Command, NoteSpec};

use super::all_tools;
use super::registry::{compact_schema, prune_defs, strip_def_descriptions};
use super::variant::tagged;
use crate::config::{SHARED_CONVENTION_PHRASES, TOOL_LIST_BUDGET_BYTES};

fn refs(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(target)) = object.get("$ref") {
                found.push(target.clone());
            }
            object.values().for_each(|child| refs(child, found));
        }
        Value::Array(items) => items.iter().for_each(|child| refs(child, found)),
        _ => {}
    }
}

#[test]
fn every_schema_is_an_object_with_resolvable_refs() {
    for tool in all_tools().tools() {
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        assert_eq!(schema["type"], "object", "{}", tool.name);
        let mut found = Vec::new();
        refs(&schema, &mut found);
        for target in found {
            let pointer = target.trim_start_matches('#');
            assert!(
                schema.pointer(pointer).is_some(),
                "{}: dangling {target}",
                tool.name
            );
        }
        assert!(
            tool.description
                .as_deref()
                .is_some_and(|text| text.len() > 20),
            "{} needs a description",
            tool.name
        );
    }
}

#[test]
fn tool_names_are_unique_and_cover_the_design() {
    let registry = all_tools();
    let names = registry.names();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "duplicate tool names");
    for expected in [
        "connection_status",
        "new_project",
        "open_project",
        "save_project",
        "project_info",
        "project_snapshot",
        "search_samples",
        "analyze_folder",
        "sample_analysis",
        "chord_progression",
        "drum_groove",
        "bassline",
        "arpeggio",
        "motif",
        "song_plan",
        "add_sampler_channel",
        "write_notes",
        "create_pattern",
        "move_pattern",
        "place_pattern_clips",
        "arrange_sections",
        "write_drum_groove",
        "set_mixer_track",
        "add_effect",
        "move_effect",
        "replace_effect",
        "unmute_all_mixer_tracks",
        "create_automation",
        "render_wav",
        "render_stems",
        "render_report",
        "view_audio",
        "audition_sounds",
        "check_mix",
        "check_notes",
        "pattern_stats",
        "consolidate_clips",
        "bounce_pattern",
        "play",
        "stop",
        "select_pattern",
        "show_panel",
        "select_channel",
        "open_piano_roll",
        "edit_pattern",
        "describe_ui",
        "set_edit_patterns_in",
        "set_ghost_notes",
        "clone_playlist_track",
        "delete_playlist_track",
        "make_clips_unique",
        "chop_clips",
        "solo_playlist_track",
        "transpose_pattern",
        "transform_notes",
        "auto_name_playlist_track",
        "set_clip_source",
        "set_audio_clip_fades",
        "set_audio_clip_stretch",
        "set_audio_clip_gain",
        "set_clips_muted",
        "fit_audio_clip_to_tempo",
        "add_time_marker",
        "set_time_marker",
        "delete_time_marker",
        "set_loop_region",
        "clear_loop_region",
        "set_launch_slot",
        "set_performance_mode",
        "launch",
        "apply_batch",
        "mix_analyze",
        "mix_apply_suggestions",
        "set_plan",
        "set_build",
        "set_render",
        "set_swing",
        "set_mpe",
        "clone_channel",
        "move_channel",
        "fill_steps",
        "transform_steps",
        "assign_free_mixer_track",
        "rename_channel_group",
        "export_midi",
        "import_midi",
        "link_controller",
        "unlink_controller",
        "list_controller_links",
        "dump_score_log",
        "set_effect_impulse",
        "set_stutter_pattern",
        "edit_chain",
        "load_slicer_loop",
        "load_drum_pad",
        "load_grain_sample",
        "load_preset",
        "list_presets",
        "randomize_processor",
        "save_preset",
        "edit_preset",
        "dump_slices",
        "analyze_audio",
        "chop_audio",
        "audio_to_midi",
        "chop_pattern",
        "resample",
        "export_package",
        "edit_audio_file",
        "open_audio_editor",
        "edit_pitch",
        "open_pitch_editor",
        "read_visualizer",
        "read_effect_meters",
        "open_package",
        "import_flp",
        "new_from_template",
        "save_template",
        "list_templates",
        "select_take",
        "set_record_filter",
        "set_theme",
        "set_plugin_sandbox",
        "reload_plugin",
        "set_sandbox_default",
        "set_pitch_correction",
    ] {
        assert!(names.contains(&expected), "missing {expected}");
    }
}

#[test]
fn variant_schema_drops_the_tag() {
    let registry = all_tools();
    let tool = registry
        .tools()
        .into_iter()
        .find(|tool| tool.name == "write_notes")
        .unwrap();
    let properties = tool.input_schema["properties"].as_object().unwrap();
    assert!(!properties.contains_key("op"));
    assert!(properties.contains_key("notes"));
    assert!(tool.input_schema.contains_key("$defs"));
}

#[test]
fn composed_notes_parse_as_write_notes_arguments() {
    let notes = studio_compose::chord_notes(
        &[studio_compose::Chord::new(
            "A".parse().unwrap(),
            studio_compose::ChordQuality::Minor,
        )],
        studio_compose::Voicing::default(),
        16,
        0.7,
    )
    .unwrap();
    let args = serde_json::json!({"pattern": 1, "channel": 2, "notes": notes});
    let command: Command = tagged(args, "op", "write_notes").unwrap();
    let Command::WriteNotes { notes: parsed, .. } = command else {
        panic!("wrong command");
    };
    assert_eq!(parsed.len(), notes.len());
    let first: &NoteSpec = &parsed[0];
    assert_eq!(first.key, notes[0].key);
}

#[test]
fn song_plan_sections_parse_as_arrange_sections() {
    let plan = studio_compose::song_plan(
        studio_compose::Genre::House,
        studio_core::time::TimeSignature::default(),
    );
    let value = serde_json::to_value(&plan.sections).unwrap();
    let parsed: Vec<super::bulk::SectionArg> = serde_json::from_value(value).unwrap();
    assert_eq!(parsed.len(), plan.sections.len());
    for (arg, section) in parsed.iter().zip(&plan.sections) {
        assert_eq!(arg.start, section.start.0);
        assert_eq!(arg.length, section.length.0);
        assert_eq!(arg.elements, section.elements);
    }
}

#[test]
fn unknown_tools_suggest_close_names() {
    let tools = all_tools();
    let mut studio = crate::backend::Studio::default();
    let error = tools
        .call(&mut studio, "snapshot", Value::Null)
        .unwrap_err()
        .to_string();
    assert!(error.contains("did you mean project_snapshot"), "{error}");
    let error = tools
        .call(&mut studio, "zzzzzzzz", Value::Null)
        .unwrap_err()
        .to_string();
    assert!(error.contains("tools/list"), "{error}");
}

fn call(name: &str, args: Value) -> Result<Value, String> {
    let tools = all_tools();
    let mut studio = crate::backend::Studio::default();
    tools
        .call(&mut studio, name, args)
        .map(|result| serde_json::to_value(result).unwrap())
        .map_err(|error| error.to_string())
}

fn text_json(result: &Value) -> Value {
    if result.get("content").is_none() {
        return result.clone();
    }
    let text = result["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

#[test]
fn drum_groove_takes_a_reference_grid_and_rejects_typos() {
    for (tool, fields) in [
        (
            "drum_groove",
            &[
                "grid", "swing", "seed", "fills", "crash", "variant", "humanize",
            ][..],
        ),
        (
            "write_drum_groove",
            &["grid", "swing", "seed", "fills", "crash", "humanize"][..],
        ),
        (
            "chord_progression",
            &["voice_leading", "rhythm", "extension", "voicing"][..],
        ),
        (
            "voice_chords",
            &["voice_leading", "rhythm", "key", "genre"][..],
        ),
        (
            "bassline",
            &["kick", "beats", "busyness", "approach", "genre"][..],
        ),
        (
            "motif",
            &["chords", "steps_per_chord", "genre", "humanize"][..],
        ),
    ] {
        let registry = all_tools();
        let schema = registry
            .tools()
            .into_iter()
            .find(|t| t.name == tool)
            .unwrap()
            .input_schema;
        let properties = schema["properties"].as_object().unwrap();
        for field in fields {
            assert!(properties.contains_key(*field), "{tool} lacks {field}");
        }
    }
    let kick: Vec<f64> = (0..16)
        .map(|i| if i % 4 == 0 { 1.0 } else { 0.0 })
        .collect();
    let result = call(
        "drum_groove",
        serde_json::json!({"genre": "trap", "steps": 32, "swing": 0.3, "fills": false,
                           "crash": true, "seed": 2,
                           "grid": [{"lane": "kick", "steps": kick}]}),
    )
    .unwrap();
    let result = text_json(&result);
    assert_eq!(result["swing"], 0.3f32 as f64);
    let lanes = result["lanes"].as_array().unwrap();
    let kick_lane = lanes.iter().find(|l| l["lane"] == "kick").unwrap();
    assert_eq!(kick_lane["kit_key"], 36);
    let crash_lane = lanes.iter().find(|l| l["lane"] == "crash").unwrap();
    assert!(crash_lane["kit_key"].is_null());
    let hits: Vec<usize> = kick_lane["velocities"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, v)| v.as_f64().unwrap() > 0.0)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hits, [0, 4, 8, 12, 16, 20, 24, 28]);
    assert!(lanes.iter().any(|l| l["lane"] == "crash"));
    let typo = call(
        "drum_groove",
        serde_json::json!({"genre": "trap", "swng": 0.3}),
    );
    assert!(typo.unwrap_err().contains("swng"));
    let typo = call(
        "write_drum_groove",
        serde_json::json!({"pattern": 1, "genre": "trap", "channels": [], "fils": false}),
    );
    assert!(typo.unwrap_err().contains("fils"));
    let bad = call(
        "drum_groove",
        serde_json::json!({"genre": "house", "grid": [{"lane": "kick", "steps": [3.0]}]}),
    );
    assert!(bad.unwrap_err().contains("grid"));
}

#[test]
fn chord_tools_voice_lead_and_take_styles() {
    let result = text_json(
        &call(
            "chord_progression",
            serde_json::json!({"key": {"root": "A", "scale": "minor"}, "numerals": "i-VI-III-VII",
                               "genre": "lofi", "rhythm": "pumps"}),
        )
        .unwrap(),
    );
    assert_eq!(result["chord_names"][0], "Am9");
    assert_eq!(result["rhythm"], "pumps");
    assert_eq!(result["voicings"].as_array().unwrap().len(), 4);
    let typo = call(
        "chord_progression",
        serde_json::json!({"key": {"root": "A", "scale": "minor"}, "numerals": "i",
                           "voice_leding": true}),
    );
    assert!(typo.unwrap_err().contains("voice_leding"));
    let voiced = text_json(
        &call(
            "voice_chords",
            serde_json::json!({"chords": result["chords"], "voice_leading": false,
                               "humanize": {"timing_ticks": 0, "velocity": 0}}),
        )
        .unwrap(),
    );
    assert_eq!(voiced["rhythm"], "sustained");
    assert!(!voiced["notes"].as_array().unwrap().is_empty());
}

#[test]
fn bassline_glides_pass_through_write_notes() {
    let result = text_json(
        &call(
            "bassline",
            serde_json::json!({"chords": [{"root": "A", "quality": "minor"}, {"root": "F", "quality": "major"}],
                               "genre": "trap", "kick": [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0],
                               "busyness": 0.6, "seed": 3}),
        )
        .unwrap(),
    );
    let notes = result["notes"].as_array().unwrap();
    assert!(notes.iter().any(|n| n["glide"] == "portamento"), "{result}");
    let args = serde_json::json!({"pattern": 1, "channel": 2, "notes": notes});
    let command: Command = tagged(args, "op", "write_notes").unwrap();
    let Command::WriteNotes { notes: parsed, .. } = command else {
        panic!("wrong command");
    };
    assert_eq!(parsed.len(), notes.len());
    assert!(parsed.iter().any(|n| n.glide.is_some()));
    let beats = text_json(
        &call(
            "bassline",
            serde_json::json!({"chords": [{"root": "C", "quality": "major"}],
                               "beats": [0, null, 12, 7]}),
        )
        .unwrap(),
    );
    assert_eq!(beats["notes"].as_array().unwrap().len(), 3);
}

#[test]
fn motif_and_song_plan_carry_the_new_shape() {
    let melody = text_json(
        &call(
            "motif",
            serde_json::json!({"key": {"root": "A", "scale": "minor"}, "seed": 5, "steps": 64,
                               "chords": [{"root": "A", "quality": "minor"}, {"root": "F", "quality": "major"}]}),
        )
        .unwrap(),
    );
    assert!(!melody["notes"].as_array().unwrap().is_empty());
    let plan = text_json(&call("song_plan", serde_json::json!({"genre": "house"})).unwrap());
    assert!(plan["energy"].as_array().unwrap().len() > 10);
    assert!(plan["sections"][0]["entering"].is_array());
}

#[test]
fn arpeggio_accents_the_downbeat() {
    let result = text_json(
        &call(
            "arpeggio",
            serde_json::json!({"chords": [{"root": "A", "quality": "minor"}], "genre": "house",
                               "humanize": {"timing_ticks": 0, "velocity": 0}}),
        )
        .unwrap(),
    );
    let notes = result["notes"].as_array().unwrap();
    let velocity = |i: usize| notes[i]["velocity"].as_f64().unwrap();
    assert!(velocity(0) > velocity(1), "{result}");
}

#[test]
fn every_schema_carries_only_the_defs_it_references() {
    for tool in all_tools().tools() {
        let schema = tool.input_schema.as_ref();
        let Some(Value::Object(defs)) = schema.get("$defs") else {
            continue;
        };
        assert!(!defs.is_empty(), "{}: empty $defs", tool.name);
        let mut pruned = schema.clone();
        prune_defs(&mut pruned);
        assert_eq!(
            pruned
                .get("$defs")
                .and_then(Value::as_object)
                .map(|defs| defs.len()),
            Some(defs.len()),
            "{}: unreferenced $defs",
            tool.name
        );
    }
}

#[test]
fn prune_defs_follows_refs_through_defs() {
    let schema = serde_json::json!({
        "type": "object",
        "properties": {"x": {"$ref": "#/$defs/A"}},
        "$defs": {
            "A": {"items": {"$ref": "#/$defs/B"}},
            "B": {"type": "integer"},
            "Unused": {"$ref": "#/$defs/B"}
        }
    });
    let Value::Object(mut schema) = schema else {
        panic!("object");
    };
    prune_defs(&mut schema);
    let mut kept: Vec<&String> = schema["$defs"].as_object().unwrap().keys().collect();
    kept.sort_unstable();
    assert_eq!(kept, ["A", "B"]);
}

#[test]
fn descriptions_leave_shared_conventions_to_the_instructions() {
    for tool in all_tools().tools() {
        let description = tool.description.as_deref().unwrap_or_default();
        for phrase in SHARED_CONVENTION_PHRASES {
            assert!(
                !description.contains(phrase),
                "{}: {phrase:?} belongs in INSTRUCTIONS",
                tool.name
            );
        }
    }
    for phrase in SHARED_CONVENTION_PHRASES {
        assert!(
            crate::config::INSTRUCTIONS.contains(phrase),
            "INSTRUCTIONS lacks {phrase:?}"
        );
    }
}

#[test]
fn tool_list_stays_within_its_budget() {
    let tools = all_tools().tools();
    let size = serde_json::to_string(&tools).unwrap().len();
    let text: usize = tools
        .iter()
        .map(|tool| tool.name.len() + tool.description.as_deref().map_or(0, str::len))
        .sum();
    let schemas: usize = tools
        .iter()
        .map(|tool| {
            serde_json::to_string(tool.input_schema.as_ref())
                .unwrap()
                .len()
        })
        .sum();
    eprintln!(
        "tools/list: {} tools, {size} bytes; names and descriptions {text}, schemas {schemas}, \
         instructions {}",
        tools.len(),
        crate::config::INSTRUCTIONS.len()
    );
    assert!(
        size <= TOOL_LIST_BUDGET_BYTES,
        "tools/list is {size} bytes, past the {TOOL_LIST_BUDGET_BYTES} byte budget"
    );
}

/// The formula examples in docs/mcp.md and the create_internal_controller
/// description, with the output each gives at beat 0.5 and knob a at 1.
const FORMULA_EXAMPLES: [(&str, f64); 7] = [
    ("0.5 + 0.5 * sin(beat * pi)", 1.0),
    ("1 - a * (0.5 + 0.5 * sin(beat * 8 * pi))", 0.5),
    ("0.5 + 0.5 * sin(beat * 2 * pi * (1 + 7 * a))", 0.5),
    ("frac(beat / 4)", 0.125),
    ("floor(frac(beat * 2) * 2)", 0.0),
    ("0.5 + 0.5 * sin(time * 2 * pi * 0.25)", 0.5),
    ("b + (c - b) * a", 0.0),
];

#[test]
fn documented_formula_examples_parse_and_evaluate() {
    let inputs = studio_core::FormulaInputs {
        a: 1.0,
        beat: 0.5,
        ..Default::default()
    };
    for (text, expected) in FORMULA_EXAMPLES {
        let formula = studio_core::parse_formula(text).unwrap();
        let value = formula.eval(&inputs);
        assert!((value - expected).abs() < 1e-9, "{text}: {value}");
    }
    let docs = include_str!("../../../../docs/mcp.md");
    for (text, _) in FORMULA_EXAMPLES {
        assert!(docs.contains(text), "docs/mcp.md lacks {text}");
    }
}

/// Every string `description` under `value`, outside data keywords.
fn descriptions(value: &Value) -> usize {
    match value {
        Value::Object(object) => {
            usize::from(object.get("description").is_some_and(Value::is_string))
                + object
                    .iter()
                    .filter(|(key, _)| key.as_str() != "default")
                    .map(|(_, child)| descriptions(child))
                    .sum::<usize>()
        }
        Value::Array(items) => items.iter().map(descriptions).sum(),
        _ => 0,
    }
}

#[test]
fn batch_tools_keep_their_own_descriptions_and_drop_the_commands() {
    let tools = all_tools().tools();
    for name in ["apply_batch", "mix_apply_suggestions"] {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        let schema = tool.input_schema.as_ref();
        let defs = schema.get("$defs").expect("command definitions");
        assert!(
            defs.as_object().is_some_and(|defs| !defs.is_empty()),
            "{name}"
        );
        assert_eq!(descriptions(defs), 0, "{name}");
        let properties = schema.get("properties").expect("properties");
        assert!(descriptions(properties) > 0, "{name}");
    }
}

#[test]
fn stripping_descriptions_keeps_fields_named_description_and_data() {
    let mut schema = serde_json::json!({
        "$defs": {
            "Clip": {
                "description": "A clip.",
                "properties": {
                    "description": {"type": "string", "description": "Its text."},
                    "mode": {"default": {"description": "kept"}, "type": "object"}
                }
            }
        }
    })
    .as_object()
    .unwrap()
    .clone();
    strip_def_descriptions(&mut schema);
    assert_eq!(
        Value::Object(schema),
        serde_json::json!({
            "$defs": {
                "Clip": {
                    "properties": {
                        "description": {"type": "string"},
                        "mode": {"default": {"description": "kept"}, "type": "object"}
                    }
                }
            }
        })
    );
}

#[test]
fn compacting_drops_only_what_adds_nothing() {
    let mut schema = serde_json::json!({
        "properties": {
            "format": {"type": "integer", "format": "uint8", "minimum": 0, "maximum": 255},
            "name": {"type": ["string", "null"], "default": null, "description": "Its name."},
            "gain": {"type": "number", "format": "float", "default": 1.0},
            "bare": {"oneOf": [
                {"type": "string", "const": "a"},
                {"type": "string", "const": "b"}
            ]},
            "documented": {"oneOf": [
                {"type": "string", "const": "a", "description": "First."},
                {"type": "string", "const": "b"}
            ]}
        }
    });
    compact_schema(&mut schema);
    assert_eq!(
        schema,
        serde_json::json!({
            "properties": {
                "format": {"type": "integer", "minimum": 0, "maximum": 255},
                "name": {"type": ["string", "null"], "description": "Its name."},
                "gain": {"type": "number", "default": 1.0},
                "bare": {"type": "string", "enum": ["a", "b"]},
                "documented": {"oneOf": [
                    {"type": "string", "const": "a", "description": "First."},
                    {"type": "string", "const": "b"}
                ]}
            }
        })
    );
}

#[test]
fn planned_commands_need_only_an_op() {
    let tools = all_tools().tools();
    let command = |name: &str| {
        let tool = tools.iter().find(|tool| tool.name == name).unwrap();
        tool.input_schema["$defs"]["Command"].clone()
    };
    assert_eq!(
        command("mix_apply_suggestions")["required"],
        serde_json::json!(["op"])
    );
    // apply_batch still spells out every command.
    let spelled_out = command("apply_batch");
    assert!(spelled_out["oneOf"].as_array().unwrap().len() > 50);
}
