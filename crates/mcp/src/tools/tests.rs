#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use serde_json::Value;
use studio_control::{Command, NoteSpec};

use super::all_tools;
use super::variant::tagged;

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
        "consolidate_clips",
        "play",
        "stop",
        "select_pattern",
        "show_panel",
        "select_channel",
        "open_piano_roll",
        "edit_pattern",
        "describe_ui",
        "set_edit_patterns_in",
        "clone_playlist_track",
        "delete_playlist_track",
        "make_clips_unique",
        "set_clip_source",
        "set_audio_clip_fades",
        "set_audio_clip_stretch",
        "add_time_marker",
        "set_time_marker",
        "delete_time_marker",
        "set_loop_region",
        "clear_loop_region",
        "apply_batch",
        "mix_analyze",
        "mix_apply_suggestions",
        "set_plan",
        "set_build",
        "set_render",
        "set_swing",
        "clone_channel",
        "move_channel",
        "fill_steps",
        "assign_free_mixer_track",
        "export_midi",
        "import_midi",
        "link_controller",
        "unlink_controller",
        "list_controller_links",
        "dump_score_log",
        "set_effect_impulse",
        "load_slicer_loop",
        "load_drum_pad",
        "load_grain_sample",
        "load_preset",
        "list_presets",
        "dump_slices",
        "export_package",
        "edit_audio_file",
        "open_audio_editor",
        "read_visualizer",
        "open_package",
        "new_from_template",
        "save_template",
        "list_templates",
        "select_take",
        "set_record_filter",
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
