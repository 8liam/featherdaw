#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Spawns the binary, then builds and renders a 4-bar drum and bass song
//! headlessly from the compose helpers.

mod common;

use common::{Client, Sandbox};
use serde_json::{Value, json};
use studio_control::config::MAX_BATCH_COMMANDS;

const BAR_TICKS: u64 = 384;
const BARS: u64 = 4;
const STEP_TICKS: u64 = 24;

#[test]
fn builds_and_renders_a_drum_and_bass_song() {
    let sandbox = Sandbox::new();
    let kick = sandbox.write_tone("Kick 01.wav", 55.0, 0.4, 12.0);
    let bass = sandbox.write_tone("Bass C.wav", 261.63, 1.5, 1.0);
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 440.0, 0.2, 5.0);
    sandbox.write_library_config();

    let mut client = Client::spawn(&sandbox);
    let names = client.tool_names();
    assert!(names.len() >= 50, "only {} tools", names.len());
    for name in [
        "write_notes",
        "render_wav",
        "render_stems",
        "consolidate_clips",
        "bounce_pattern",
        "arrange_sections",
        "connection_status",
    ] {
        assert!(names.iter().any(|n| n == name), "missing {name}");
    }

    let status = client.call("connection_status", json!({}));
    assert_eq!(status["mode"], "headless");
    // Only the running app has an engine to report.
    assert!(status.get("engine").is_none(), "{status}");

    // Library: search by name, analyze, search by class.
    let found = client.call("search_samples", json!({"text": "kick"}));
    assert_eq!(found["results"][0]["path"], json!(kick));
    let analyzed = client.call("analyze_folder", json!({}));
    assert_eq!(analyzed["analyzed"], 2);
    let tonal = client.call("search_samples", json!({"playback": "one_shot"}));
    assert!(tonal["matched"].as_u64().unwrap() >= 1);

    // Compose: drums, chords and a bassline, four bars.
    let steps = BARS * 16;
    let groove = client.call("drum_groove", json!({"genre": "house", "steps": steps}));
    assert!(!groove["lanes"].as_array().unwrap().is_empty());
    let progression = client.call(
        "chord_progression",
        json!({"key": {"root": "A", "scale": "minor"}, "numerals": "i-VI-III-VII"}),
    );
    assert_eq!(progression["chords"].as_array().unwrap().len(), 4);
    let bassline = client.call(
        "bassline",
        json!({"chords": progression["chords"], "rhythm": "offbeat", "steps_per_chord": 16}),
    );
    assert!(!bassline["notes"].as_array().unwrap().is_empty());
    let plan = client.call("song_plan", json!({"genre": "house"}));
    assert!(!plan["sections"].as_array().unwrap().is_empty());

    // Build: channels, a pattern, notes, clips.
    client.call("set_tempo", json!({"bpm": 124.0}));
    let kick_channel = client.call(
        "add_sampler_channel",
        json!({"sample": kick, "name": "Kick"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let bass_channel = client.call(
        "add_sampler_channel",
        json!({"sample": bass, "name": "Bass"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let rejected = client.try_call("add_sampler_channel", json!({"sample": outside}));
    assert!(rejected.unwrap_err().contains("outside the library"));

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Groove", "length_steps": steps}),
    )["pattern"]
        .as_u64()
        .unwrap();
    let written = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "house", "steps": steps,
               "channels": [{"lane": "kick", "channel": kick_channel}]}),
    );
    assert_eq!(written["written"][0]["lane"], "kick");
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": bass_channel, "notes": bassline["notes"]}),
    );
    let keys = |client: &mut Client| -> Vec<u64> {
        let detail = client.call("get_pattern", json!({"pattern": pattern}));
        let lanes = detail["lanes"].as_array().unwrap().clone();
        let bass = lanes
            .iter()
            .find(|lane| lane["channel"] == bass_channel)
            .unwrap()
            .clone();
        bass["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["key"].as_u64().unwrap())
            .collect()
    };
    let before = keys(&mut client);
    client.call(
        "transpose_pattern",
        json!({"pattern": pattern, "semitones": -12}),
    );
    let after = keys(&mut client);
    assert_eq!(after, before.iter().map(|k| k - 12).collect::<Vec<_>>());
    client.call(
        "transpose_pattern",
        json!({"pattern": pattern, "semitones": 12}),
    );

    // Insert a pattern first, then move it back to the end.
    let intro = client.call("create_pattern", json!({"name": "Intro", "index": 0}))["pattern"]
        .as_u64()
        .unwrap();
    let names = |client: &mut Client| -> Vec<String> {
        client.call("project_snapshot", json!({}))["patterns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pattern| pattern["name"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(&mut client).first().map(String::as_str),
        Some("Intro")
    );
    let last = names(&mut client).len() - 1;
    client.call("move_pattern", json!({"pattern": intro, "to": last}));
    assert_eq!(names(&mut client).last().map(String::as_str), Some("Intro"));
    let past_end = client.try_call("move_pattern", json!({"pattern": intro, "to": last + 1}));
    assert!(past_end.is_err());

    // Channel rack: swing, clone, move, fill and free mixer routing.
    client.call("set_swing", json!({"amount": 0.5}));
    assert_eq!(client.call("project_info", json!({}))["swing"], 0.5);
    let mpe = client.call("set_mpe", json!({"mode": "lower", "bend_range": 24}));
    assert_eq!(
        mpe["state"]["mpe"],
        json!({"mode": "lower", "members": 15, "bend_range": 24}),
        "readback: {mpe}"
    );
    assert!(client.try_call("set_mpe", json!({"members": 16})).is_err());
    let kick_copy = client.call("clone_channel", json!({"channel": kick_channel}))["channel"]
        .as_u64()
        .unwrap();
    client.call("move_channel", json!({"channel": kick_copy, "index": 0}));
    let filled = client.call(
        "fill_steps",
        json!({"pattern": pattern, "channel": kick_copy, "every": 2}),
    );
    assert_eq!(filled["added"].as_array().unwrap().len() as u64, steps / 2);
    let offbeat = client.call(
        "fill_steps",
        json!({"pattern": pattern, "channel": kick_copy, "every": 4, "offset": 2}),
    );
    assert_eq!(offbeat["added"].as_array().unwrap().len() as u64, steps / 4);
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let lane = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == kick_copy)
        .unwrap();
    let added = offbeat["added"].as_array().unwrap();
    let starts = lane["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|note| added.contains(&note["id"]))
        .map(|note| note["start"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(&starts[..2], &[2 * STEP_TICKS, 6 * STEP_TICKS], "{detail}");
    // An instrument channel plays the key fill_steps is given.
    let kit = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.drums"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let snare = client.call(
        "fill_steps",
        json!({"pattern": pattern, "channel": kit, "every": 8, "offset": 4, "key": 38}),
    );
    assert_eq!(snare["added"].as_array().unwrap().len() as u64, steps / 8);
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let keys: Vec<u64> = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == kit)
        .unwrap()["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["key"].as_u64().unwrap())
        .collect();
    assert!(keys.iter().all(|key| *key == 38), "{detail}");
    let rooted = client.try_call(
        "set_channel",
        json!({"channel": kit, "setting": {"setting": "root_key", "value": 36}}),
    );
    assert!(rooted.unwrap_err().contains("fill_steps"));
    client.call("delete_channel", json!({"channel": kit}));
    let late = client.try_call(
        "fill_steps",
        json!({"pattern": pattern, "channel": kick_copy, "every": 4, "offset": 4}),
    );
    assert!(late.unwrap_err().contains("invalid_argument"));
    // Step transforms, channel loops, filter groups and accents.
    let lane_starts = |client: &mut Client, channel: u64| -> Vec<u64> {
        let detail = client.call("get_pattern", json!({"pattern": pattern}));
        detail["lanes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|lane| lane["channel"] == channel)
            .map_or_else(Vec::new, |lane| {
                lane["notes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|note| note["start"].as_u64().unwrap() / STEP_TICKS)
                    .collect()
            })
    };
    client.call(
        "clear_notes",
        json!({"pattern": pattern, "channel": kick_copy}),
    );
    client.call(
        "fill_steps",
        json!({"pattern": pattern, "channel": kick_copy, "every": 4}),
    );
    client.call(
        "transform_steps",
        json!({"pattern": pattern, "channel": kick_copy, "transform": {"kind": "shift", "by": 1}}),
    );
    let shifted = lane_starts(&mut client, kick_copy);
    assert_eq!(&shifted[..2], &[1, 5]);
    client.call(
        "transform_steps",
        json!({"pattern": pattern, "channel": kick_copy, "transform": {"kind": "reverse"}}),
    );
    let reversed = lane_starts(&mut client, kick_copy);
    assert_eq!(reversed.last().copied(), Some(steps - 2));
    let random = json!({"pattern": pattern, "channel": kick_copy,
        "transform": {"kind": "randomize", "seed": 7, "density": 0.5}});
    client.call("transform_steps", random.clone());
    let first_draw = lane_starts(&mut client, kick_copy);
    client.call("transform_steps", random);
    assert_eq!(
        lane_starts(&mut client, kick_copy),
        first_draw,
        "a seed repeats"
    );
    let dense = client.try_call(
        "transform_steps",
        json!({"pattern": pattern, "channel": kick_copy,
               "transform": {"kind": "randomize", "seed": 1, "density": 2.0}}),
    );
    assert!(dense.unwrap_err().contains("density"));
    client.call(
        "set_channel",
        json!({"channel": kick_copy, "setting": {"setting": "loop_steps", "value": 3}}),
    );
    client.call(
        "set_channel",
        json!({"channel": kick_copy, "setting": {"setting": "group", "value": "Drums"}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let summary = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|channel| channel["id"] == kick_copy)
        .unwrap()
        .clone();
    assert_eq!(summary["loop_steps"], 3, "{summary}");
    assert_eq!(summary["group"], "Drums", "{summary}");
    client.call(
        "transform_steps",
        json!({"pattern": pattern, "channel": kick_copy, "transform": {"kind": "reverse"}}),
    );
    let looped = client.try_call(
        "set_channel",
        json!({"channel": kick_copy, "setting": {"setting": "loop_steps", "value": 0}}),
    );
    assert!(looped.unwrap_err().contains("loop_steps"));
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": kick_copy, "mode": "replace_lane",
               "notes": [{"start": 0, "length": STEP_TICKS, "key": 60, "accent": true}]}),
    );
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let accented = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == kick_copy)
        .unwrap()["notes"][0]["accent"]
        .clone();
    assert_eq!(accented, true, "{detail}");
    for (setting, value, steps) in [("loop_bars", 1, 16), ("loop_beats", 3, 12)] {
        let set = client.call(
            "set_channel",
            json!({"channel": kick_copy, "setting": {"setting": setting, "value": value}}),
        );
        assert_eq!(set["state"]["loop_steps"], steps, "{set}");
    }
    let shifted = client.call(
        "set_channel",
        json!({"channel": kick_copy, "setting": {"setting": "time_shift", "value": 0.5}}),
    );
    assert_eq!(shifted["state"]["voice"]["time_shift"], 0.5, "{shifted}");
    let renamed = client.call(
        "rename_channel_group",
        json!({"group": "Drums", "name": "Beats"}),
    );
    assert_eq!(renamed["state"]["groups"]["Beats"], json!([kick_copy]));
    let missing = client.try_call(
        "rename_channel_group",
        json!({"group": "Drums", "name": "Beats"}),
    );
    assert!(missing.unwrap_err().contains("Beats"));
    let deleted = client.call(
        "rename_channel_group",
        json!({"group": "Beats", "name": null}),
    );
    assert_eq!(deleted["state"]["groups"], json!({}), "{deleted}");
    let routed = client.call("assign_free_mixer_track", json!({"channel": kick_copy}));
    assert!(routed["track"].as_u64().unwrap() >= 1);
    client.call("delete_channel", json!({"channel": kick_copy}));

    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let arranged = client.call(
        "arrange_sections",
        json!({"sections": [{"start": 0, "length": BARS * BAR_TICKS, "elements": ["drums", "bass"]}],
               "parts": [{"element": "drums", "pattern": pattern, "track": track}]}),
    );
    assert_eq!(arranged["clips_placed"], 1);
    // A section can swap in another pattern for one element.
    let busy = client.call("create_pattern", json!({"name": "Busy drums"}))["pattern"]
        .as_u64()
        .unwrap();
    let swapped = client.call(
        "arrange_sections",
        json!({"sections": [{"start": 0, "length": BARS * BAR_TICKS, "elements": ["drums"],
                             "patterns": [{"element": "drums", "pattern": busy}]}],
               "parts": [{"element": "drums", "pattern": pattern, "track": track}]}),
    );
    assert!(swapped["clips_placed"].as_u64().unwrap() >= 1, "{swapped}");
    let clips = client.call("project_snapshot", json!({}))["clips"].clone();
    assert!(
        clips
            .as_array()
            .unwrap()
            .iter()
            .any(|clip| clip.to_string().contains(&format!("\"pattern\":{busy}"))),
        "{clips}"
    );
    let orphan = client.try_call(
        "arrange_sections",
        json!({"sections": [{"start": 0, "length": BAR_TICKS,
                             "patterns": [{"element": "bass", "pattern": busy}]}],
               "parts": [{"element": "drums", "pattern": pattern, "track": track}]}),
    );
    assert!(orphan.unwrap_err().contains("no part"));
    client.call("undo", json!({}));
    client.call("delete_pattern", json!({"pattern": busy}));

    let info = client.call("project_info", json!({}));
    assert_eq!(info["song_length"], BARS * BAR_TICKS);

    // Mix: master volume, one undo step through a batch.
    client.call(
        "apply_batch",
        json!({"label": "Mix", "commands": [
            {"op": "set_mixer_track", "track": 0, "setting": {"setting": "volume", "value": 0.9}},
            {"op": "set_channel", "channel": bass_channel, "setting": {"setting": "volume", "value": 0.7}}
        ]}),
    );

    // Render and measure.
    let wav = sandbox.path("song.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(rendered["peak"].as_f64().unwrap() > 0.01, "{rendered}");
    let expected_secs = (BARS * 4) as f64 * 60.0 / 124.0;
    assert!(
        rendered["duration_secs"].as_f64().unwrap() >= expected_secs - 0.1,
        "{rendered}"
    );
    assert!(rendered["measured"]["peak_dbfs"].is_number(), "{rendered}");
    // The project tempo is reported as is; the audio guess is an estimate
    // kept within half an octave of it.
    assert_eq!(rendered["measured"]["tempo_bpm"], 124.0, "{rendered}");
    if let Some(estimate) = rendered["measured"]["tempo_estimate_bpm"].as_f64() {
        assert!((87.0..=176.0).contains(&estimate), "{rendered}");
    }
    assert!(rendered["measured"].get("key").is_none(), "{rendered}");
    assert!(wav.is_file());

    // Other formats, a stretch, a tail mode, and stems.
    let flac = sandbox.path("loop.flac");
    let looped = client.call(
        "render_wav",
        json!({"path": flac, "tail": "wrap", "range": {"ticks": {"start": 0, "end": 384}}}),
    );
    // One bar at 124 bpm; wrap keeps the file as long as the stretch.
    let bar_frames = 4.0 * 60.0 / 124.0 * 48_000.0;
    let frames = looped["frames"].as_f64().unwrap();
    assert!((frames - bar_frames).abs() <= 1.0, "{looped}");
    assert!(flac.is_file());
    let stems_dir = sandbox.path("stems");
    std::fs::create_dir(&stems_dir).unwrap();
    let insert = client.call("assign_free_mixer_track", json!({"channel": bass_channel}));
    let stems = client.call(
        "render_stems",
        json!({"dir": stems_dir, "name": "Song", "format": "ogg"}),
    );
    let files = stems["stems"].as_array().unwrap();
    assert_eq!(files.len(), 2, "{stems}");
    assert_eq!(files[0]["track"], 0);
    assert_eq!(files[1]["track"], insert["track"]);
    assert_eq!(files[1]["silent"], false, "{stems}");
    for file in files {
        assert!(std::path::Path::new(file["path"].as_str().unwrap()).is_file());
    }
    let missing = client.try_call("render_stems", json!({"dir": sandbox.path("nope")}));
    assert!(missing.unwrap_err().contains("folder does not exist"));

    // Loudness target, its report, and the analysis of the file agree.
    let loud = client.call(
        "render_wav",
        json!({"path": sandbox.path("loud.wav"), "bit_depth": "pcm24",
               "level": {"loudness": {"lufs": -16.0, "true_peak_dbtp": -1.0}}}),
    );
    let lufs = loud["loudness"]["integrated_lufs"].as_f64().unwrap();
    let true_peak = loud["loudness"]["true_peak_dbtp"].as_f64().unwrap();
    assert!(true_peak <= -0.99, "{loud}");
    assert!(
        (lufs + 16.0).abs() < 0.05 || (true_peak + 1.0).abs() < 0.05,
        "{loud}"
    );
    let measured = loud["measured"]["loudness_lufs"].as_f64().unwrap();
    assert!((measured - lufs).abs() < 0.5, "{loud}");
    let normal = client.call(
        "render_wav",
        json!({"path": sandbox.path("normal.wav"), "bit_depth": "float32",
               "level": {"normalize": {"ceiling_dbfs": 0.0}}}),
    );
    assert!(
        (normal["peak"].as_f64().unwrap() - 1.0).abs() < 1e-3,
        "{normal}"
    );
    let level_stems = sandbox.path("level stems");
    std::fs::create_dir(&level_stems).unwrap();
    let stems = client.call(
        "render_stems",
        json!({"dir": level_stems, "level": {"normalize": {}}, "dither": false}),
    );
    let gains: Vec<&Value> = stems["stems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stem| &stem["loudness"]["gain_db"])
        .collect();
    assert!(gains.iter().all(|gain| *gain == gains[0]), "{stems}");
    let pattern = client.call("project_snapshot", json!({}))["patterns"][0]["id"].clone();
    let alone = client.call(
        "render_wav",
        json!({"path": sandbox.path("pattern.wav"), "pattern": pattern, "tail": "cut"}),
    );
    assert!(alone["frames"].as_u64().unwrap() > 0, "{alone}");
    let too_loud = client.try_call(
        "render_wav",
        json!({"path": sandbox.path("x.wav"), "level": {"loudness": {"lufs": 2.0}}}),
    );
    assert!(too_loud.unwrap_err().contains("lufs"));

    let project = sandbox.path("song.osp");
    client.call("save_project", json!({"path": project}));
    assert!(project.is_file());

    // Consolidate the first pattern clip into audio, then undo it.
    let snapshot = client.call("project_snapshot", json!({}));
    let clip = snapshot["clips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|clip| clip["source"]["type"] == "pattern")
        .unwrap_or_else(|| panic!("no pattern clip: {snapshot}"))
        .clone();
    let consolidated = client.call("consolidate_clips", json!({"clips": [clip["id"]]}));
    assert_eq!(consolidated["start"], clip["start"], "{consolidated}");
    assert_eq!(consolidated["track"], clip["track"], "{consolidated}");
    assert_eq!(consolidated["replaced"], json!([clip["id"]]));
    assert!(std::path::Path::new(consolidated["path"].as_str().unwrap()).is_file());
    client.call("undo", json!({}));
    let restored = client.call("project_snapshot", json!({}));
    assert_eq!(restored["clips"], snapshot["clips"]);

    // Bounce the same pattern to audio on another track; the pattern stays.
    let other = snapshot["tracks"][3]["id"].clone();
    let bounced = client.call(
        "bounce_pattern",
        json!({"pattern": clip["source"]["pattern"], "track": other, "start": 0, "tail": "cut"}),
    );
    assert_eq!(bounced["track"], other, "{bounced}");
    assert_eq!(bounced["replaced"], json!([]));
    assert!(std::path::Path::new(bounced["path"].as_str().unwrap()).is_file());
    let after = client.call("project_snapshot", json!({}));
    assert_eq!(
        after["clips"].as_array().unwrap().len(),
        snapshot["clips"].as_array().unwrap().len() + 1
    );
    client.call("undo", json!({}));
    let bad = client.try_call("render_wav", json!({"path": "relative.wav"}));
    assert!(bad.unwrap_err().contains("absolute"));
    for (tool, args) in [
        ("play", json!({})),
        ("launch", json!({"action": "press", "scene": 0})),
        ("show_panel", json!({"panel": "piano_roll"})),
        ("select_channel", json!({"channel": 1})),
        (
            "open_piano_roll",
            json!({"channel": 1, "pattern": 1, "at": 96}),
        ),
        ("edit_pattern", json!({"pattern": 1, "alternate": true})),
        ("describe_ui", json!({})),
        ("set_edit_patterns_in", json!({"editor": "piano_roll"})),
        ("set_ghost_notes", json!({"show": false})),
        ("set_theme", json!({"theme": "light"})),
    ] {
        let live = client.try_call(tool, args);
        assert!(live.unwrap_err().contains("live_only"), "{tool}");
    }
}

#[test]
fn playlist_tools_edit_tracks_markers_selection_and_clip_sources() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let pattern = client.call("create_pattern", json!({"name": "Hook"}))["pattern"]
        .as_u64()
        .unwrap();
    let track = client.call("add_playlist_track", json!({"name": "Top", "index": 0}))["track"]
        .as_u64()
        .unwrap();
    client.call(
        "set_playlist_track",
        json!({"track": track, "setting": {"setting": "mode", "value": "instrument"}}),
    );
    let second = client.call("project_snapshot", json!({}))["tracks"][1]["id"].clone();
    client.call(
        "set_playlist_track",
        json!({"track": second, "setting": {"setting": "mute_locked", "value": true}}),
    );
    client.call("solo_playlist_track", json!({"track": track}));
    let soloed = client.call("project_snapshot", json!({}));
    let tracks = soloed["tracks"].as_array().unwrap();
    assert_eq!(tracks[0]["muted"], false);
    assert_eq!(
        (&tracks[1]["muted"], &tracks[1]["mute_locked"]),
        (&json!(false), &json!(true))
    );
    assert!(tracks[2..].iter().all(|t| t["muted"] == true), "{soloed}");
    client.call("solo_playlist_track", json!({"track": track}));
    let unsoloed = client.call("project_snapshot", json!({}));
    assert!(
        unsoloed["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["muted"] == false)
    );
    let placed = client.call(
        "place_pattern_clips",
        json!({"clips": [
            {"track": track, "pattern": pattern, "start": 0},
            {"track": track, "pattern": pattern, "start": 384}
        ]}),
    );
    let clips: Vec<u64> = placed["clips"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_u64().unwrap())
        .collect();
    client.call("auto_name_playlist_track", json!({"track": track}));
    for (setting, value) in [("icon", json!("drums")), ("grouped", json!(true))] {
        client.call(
            "set_playlist_track",
            json!({"track": second, "setting": {"setting": setting, "value": value}}),
        );
    }
    let named = client.call("project_snapshot", json!({}));
    assert_eq!(named["tracks"][0]["name"], "Hook", "{named}");
    assert_eq!(named["tracks"][1]["icon"], "drums");
    assert_eq!(named["tracks"][1]["grouped"], true);
    let chopped = client.call("chop_clips", json!({"clips": [clips[0]], "grid": "beat"}));
    let pieces = chopped["clips"].as_array().unwrap();
    assert!(pieces.len() >= 2, "{chopped}");
    assert_eq!(pieces[0]["id"], clips[0]);
    assert_eq!(pieces[1]["start"], 96);
    let coarse = client.try_call("chop_clips", json!({"clips": [clips[0]], "grid": "bar"}));
    assert!(coarse.unwrap_err().contains("no clip crosses"));
    let unique = client.call("make_clips_unique", json!({"clips": clips}));
    let copy = unique["clips"][0]["source"]["pattern"].as_u64().unwrap();
    assert_ne!(copy, pattern);
    assert_eq!(unique["clips"][1]["source"]["pattern"], copy);
    client.call(
        "set_clip_source",
        json!({"clip": clips[1], "source": {"type": "pattern", "pattern": pattern, "offset": 48}}),
    );
    let marker = client.call("add_time_marker", json!({"at": 768}))["marker"]
        .as_u64()
        .unwrap();
    client.call(
        "set_time_marker",
        json!({"marker": marker, "name": "Break", "action": "pause", "signature": "3/4"}),
    );
    client.call("set_loop_region", json!({"start": 384, "end": 1536}));
    let empty = client.try_call("set_loop_region", json!({"start": 96, "end": 96}));
    let empty = empty.unwrap_err();
    assert!(empty.contains("must be after its start"), "{empty}");

    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["tracks"][0]["id"], track);
    assert_eq!(snapshot["tracks"][0]["mode"], "instrument");
    assert_eq!(snapshot["markers"][0]["name"], "Break");
    assert_eq!(snapshot["markers"][0]["action"], "pause");
    assert_eq!(snapshot["markers"][0]["signature"], "3/4");
    let odd = client.try_call(
        "set_time_marker",
        json!({"marker": marker, "signature": "3/5"}),
    );
    assert!(odd.unwrap_err().contains("3/5"));
    assert_eq!(snapshot["loop_region"]["end"], 1536);
    let slipped = snapshot["clips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|clip| clip["id"] == clips[1])
        .unwrap();
    assert_eq!(slipped["source"]["offset"], 48);

    client.call("clear_loop_region", json!({}));
    client.call("delete_time_marker", json!({"marker": marker}));
    let clone = client.call("clone_playlist_track", json!({"track": track}))["track"].clone();
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["tracks"][1]["id"], clone, "{snapshot}");
    assert_eq!(snapshot["tracks"][1]["mode"], "instrument");
    client.call("delete_playlist_track", json!({"track": track}));
    let snapshot = client.call("project_snapshot", json!({}));
    assert!(snapshot["markers"].as_array().unwrap().is_empty());
    assert!(snapshot["loop_region"].is_null());
    assert_ne!(snapshot["tracks"][0]["id"], track);
}

#[test]
fn arrange_sections_refuses_huge_or_overflowing_sections() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let pattern =
        client.call("create_pattern", json!({"name": "P", "length_steps": 16}))["pattern"]
            .as_u64()
            .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let parts = json!([{"element": "drums", "pattern": pattern, "track": track}]);

    let huge = client.try_call(
        "arrange_sections",
        json!({"sections": [{"start": 0, "length": u64::MAX}], "parts": parts}),
    );
    assert!(huge.unwrap_err().contains("more than"));

    // Near the end of the tick range: the loop must stop, not wrap around.
    let edge = client.try_call(
        "arrange_sections",
        json!({"sections": [{"start": u64::MAX - 10, "length": 100}], "parts": parts}),
    );
    match edge {
        Ok(placed) => assert_eq!(placed["clips_placed"], 1),
        Err(error) => assert!(
            !error.contains("panicked") && !error.contains("more than"),
            "{error}"
        ),
    }
}

#[test]
fn apply_batch_refuses_more_commands_than_the_limit() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let before = client.call("project_info", json!({}))["tempo_bpm"].clone();
    assert_ne!(before, 128.0);
    let tempo = json!({"op": "set_tempo", "bpm": 128});
    let error = client
        .try_call(
            "apply_batch",
            json!({"commands": vec![tempo.clone(); MAX_BATCH_COMMANDS + 1]}),
        )
        .unwrap_err();
    assert!(error.contains("over the limit of 10000"), "{error}");
    assert_eq!(client.call("project_info", json!({}))["tempo_bpm"], before);
    client.call(
        "apply_batch",
        json!({"commands": vec![tempo; MAX_BATCH_COMMANDS]}),
    );
    assert_eq!(client.call("project_info", json!({}))["tempo_bpm"], 128.0);
}

#[test]
fn network_paths_are_refused() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let share = r"\\192.0.2.1\share\song.osp";
    for (tool, args) in [
        ("open_project", json!({"path": share})),
        ("save_project", json!({"path": share})),
        (
            "import_midi",
            json!({"path": r"\\192.0.2.1\share\song.mid"}),
        ),
        (
            "load_preset",
            json!({"owner": {"owner": "channel", "channel": 1}, "preset": {"kind": "file", "path": r"\\192.0.2.1\s\a.ospreset"}}),
        ),
    ] {
        let error = client.try_call(tool, args).unwrap_err();
        let reason = if cfg!(windows) {
            "not a network share"
        } else {
            "must be an absolute path"
        };
        assert!(error.contains(reason), "{tool}: {error}");
    }
}

#[test]
fn set_channel_icon_round_trips_through_the_snapshot() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let snapshot = client.call("project_snapshot", json!({}));
    let channel = snapshot["channels"][0]["id"].as_u64().unwrap();
    assert!(snapshot["channels"][0].get("icon").is_none(), "{snapshot}");
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "icon", "value": "drums"}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["channels"][0]["icon"], "drums", "{snapshot}");
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "icon", "value": "none"}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert!(snapshot["channels"][0].get("icon").is_none(), "{snapshot}");
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "mute_locked", "value": true}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["channels"][0]["mute_locked"], true, "{snapshot}");
    let bad = client.try_call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "icon", "value": "tuba"}}),
    );
    assert!(bad.is_err());
}

#[test]
fn note_expression_round_trips_through_write_notes_and_get_pattern() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let snapshot = client.call("project_snapshot", json!({}));
    let channel = snapshot["channels"][0]["id"].as_u64().unwrap();
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 96, "key": 60, "release": 0.25, "mod_x": 0.1,
             "mod_y": 0.9, "glide": "slide", "color": 3, "fine_pitch": -35.0, "group": 4,
             "bend": [[0, 0.0], [48, 2.0]], "pressure": [[0, 0.5]]},
            {"start": 96, "length": 96, "key": 62, "glide": "portamento"}
        ]}),
    );
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let notes = &detail["lanes"][0]["notes"];
    assert_eq!(notes[0]["glide"], "slide", "{detail}");
    assert_eq!(notes[0]["release"], 0.25);
    assert_eq!(notes[0]["color"], 3);
    assert_eq!(notes[0]["fine_pitch"], -35.0);
    assert_eq!(notes[1]["fine_pitch"], 0.0);
    assert_eq!(notes[0]["bend"], json!([[0, 0.0], [48, 2.0]]));
    assert_eq!(notes[0]["pressure"], json!([[0, 0.5]]));
    assert!(
        notes[0].get("timbre").is_none(),
        "empty curves are left out"
    );
    assert_eq!(notes[0]["group"], 4);
    assert!(
        notes[1].get("group").is_none(),
        "ungrouped notes leave it out"
    );
    assert_eq!(notes[1]["glide"], "portamento");
    assert_eq!(notes[1]["release"], 0.5);
    let bad = client.try_call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": 24, "key": 60, "color": 16}]}),
    );
    assert!(bad.unwrap_err().contains("note color"));
    let detuned = client.try_call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": 24, "key": 60, "fine_pitch": 121.0}]}),
    );
    assert!(detuned.unwrap_err().contains("fine pitch"));
    let bent = client.try_call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": 24, "key": 60, "bend": [[9, 0.0], [3, 1.0]]}]}),
    );
    assert!(bent.unwrap_err().contains("rising tick order"));
}

#[test]
fn pitched_and_shifted_steps_stay_steps_in_the_snapshot() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let snapshot = client.call("project_snapshot", json!({}));
    let channel = snapshot["channels"][0]["id"].as_u64().unwrap();
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    // The graph editor's note and shift lanes: one step pitched up a fifth,
    // one started a quarter of a step late.
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 24, "key": 60},
            {"start": 24, "length": 24, "key": 67},
            {"start": 102, "length": 24, "key": 60}
        ]}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let lane = &snapshot["patterns"][0]["lanes"][0];
    let steps = lane["steps"].as_str().unwrap_or_default();
    assert!(steps.starts_with("xx..x."), "{lane}");
    // set_steps turns the pitched step off and the shifted one stays put.
    client.call(
        "set_steps",
        json!({"pattern": pattern, "channel": channel,
               "steps": [true, false, false, false, true]}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let lane = &snapshot["patterns"][0]["lanes"][0];
    assert_eq!(lane["notes"], 2, "{lane}");
    assert!(
        lane["steps"]
            .as_str()
            .unwrap_or_default()
            .starts_with("x...x.")
    );
}

#[test]
fn reference_grooves_and_808_glides_reach_the_pattern() {
    let sandbox = Sandbox::new();
    let kick = sandbox.write_tone("Kick 01.wav", 55.0, 0.4, 12.0);
    let bass = sandbox.write_tone("Bass C.wav", 65.41, 1.5, 1.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let kick_channel = client.call("add_sampler_channel", json!({"sample": kick}))["channel"]
        .as_u64()
        .unwrap();
    let bass_channel = client.call("add_sampler_channel", json!({"sample": bass}))["channel"]
        .as_u64()
        .unwrap();
    let pattern =
        client.call("create_pattern", json!({"name": "Ref", "length_steps": 64}))["pattern"]
            .as_u64()
            .unwrap();
    let grid = [1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0];
    let written = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "trap", "steps": 64, "fills": false,
               "humanize": {"timing_ticks": 0, "velocity": 0},
               "grid": [{"lane": "kick", "steps": grid}],
               "channels": [{"lane": "kick", "channel": kick_channel}]}),
    );
    assert_eq!(written["written"][0]["notes"], 12, "{written}");
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let lane = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == kick_channel)
        .unwrap();
    let starts: Vec<u64> = lane["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["start"].as_u64().unwrap() / 24)
        .collect();
    let wanted: Vec<u64> = (0..4)
        .flat_map(|bar| [0, 7, 10].map(|step| bar * 16 + step))
        .collect();
    assert_eq!(starts, wanted);

    // A mapped crash channel gets crashes without the flag.
    let crash = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "trap", "steps": 64,
               "channels": [{"lane": "crash", "channel": bass_channel}]}),
    );
    assert_eq!(crash["written"][0]["lane"], "crash", "{crash}");
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let lane = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == bass_channel)
        .unwrap();
    assert!(lane["notes"][0]["start"].as_u64().unwrap() < 24, "{lane}");

    // One Drum Synth channel takes every lane, each on its General MIDI key.
    let kit = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.drums"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let lanes = ["kick", "snare", "closed_hat", "open_hat", "perc"];
    let channels: Vec<serde_json::Value> = lanes
        .iter()
        .map(|lane| json!({"lane": lane, "channel": kit}))
        .collect();
    let kit_groove = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "jerk", "steps": 64, "channels": channels}),
    );
    let keys: Vec<u64> = kit_groove["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|lane| lane["key"].as_u64().unwrap())
        .collect();
    assert_eq!(keys, [36, 38, 42, 46, 37], "{kit_groove}");
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let mut played: Vec<u64> = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == kit)
        .unwrap()["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["key"].as_u64().unwrap())
        .collect();
    played.sort_unstable();
    played.dedup();
    assert_eq!(
        played,
        [36, 37, 38, 42, 46],
        "every lane survives: {detail}"
    );
    let overridden = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "jerk",
               "channels": [{"lane": "kick", "channel": kit, "key": 35}]}),
    );
    assert_eq!(overridden["written"][0]["key"], 35, "{overridden}");
    let no_crash = client.try_call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "jerk",
               "channels": [{"lane": "crash", "channel": kit}]}),
    );
    assert!(no_crash.unwrap_err().contains("no Crash sound"));
    client.call("delete_channel", json!({"channel": kit}));

    let line = client.call(
        "bassline",
        json!({"chords": [{"root": "A", "quality": "minor"}, {"root": "F", "quality": "major"},
                          {"root": "C", "quality": "major"}, {"root": "G", "quality": "major"}],
               "genre": "trap"}),
    );
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": bass_channel, "notes": line["notes"]}),
    );
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let lane = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == bass_channel)
        .unwrap();
    assert!(
        lane["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["glide"] == "portamento"),
        "{lane}"
    );
}

#[test]
fn mixer_tools_set_stereo_tools_and_edit_effect_slots() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    for (setting, value) in [
        ("phase_inverted", json!(true)),
        ("swap_stereo", json!(true)),
        ("stereo_separation", json!(-0.5)),
        ("effects_bypassed", json!(true)),
        ("muted", json!(true)),
    ] {
        client.call(
            "set_mixer_track",
            json!({"track": 1, "setting": {"setting": setting, "value": value}}),
        );
    }
    let wide = client.try_call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "stereo_separation", "value": 2.0}}),
    );
    assert!(wide.unwrap_err().contains("separation"));

    let add = |client: &mut Client, processor: &str| {
        client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
            .as_u64()
            .unwrap()
    };
    let reverb = add(&mut client, "openstudio.reverb");
    let delay = add(&mut client, "openstudio.delay");
    client.call("move_effect", json!({"slot": delay, "index": 0}));
    client.call(
        "replace_effect",
        json!({"slot": reverb, "processor": "openstudio.eq"}),
    );
    let unknown = client.try_call(
        "replace_effect",
        json!({"slot": reverb, "processor": "nope.missing"}),
    );
    assert!(unknown.is_err());
    client.call(
        "set_effect",
        json!({"slot": reverb, "setting": {"setting": "name", "value": "Tone"}}),
    );

    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["phase_inverted"], true, "{track}");
    assert_eq!(track["swap_stereo"], true);
    assert_eq!(track["stereo_separation"], -0.5);
    assert_eq!(track["effects_bypassed"], true);
    assert_eq!(track["effects"][0]["slot"], delay);
    assert_eq!(track["effects"][1]["processor"], "openstudio.eq");
    assert_eq!(track["effects"][1]["name"], "Tone");

    client.call("unmute_all_mixer_tracks", json!({}));
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["muted"], false);
}

#[test]
fn errors_name_the_field_value_and_valid_ids() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let missing = client
        .try_call(
            "set_channel",
            json!({"channel": 999, "setting": {"setting": "volume", "value": 0.5}}),
        )
        .unwrap_err();
    assert_eq!(
        missing,
        "not_found: channel 999 not found; valid channel ids: 1, 2, 3, 4"
    );

    let range = client
        .try_call(
            "set_mixer_track",
            json!({"track": 0, "setting": {"setting": "volume", "value": 3.0}}),
        )
        .unwrap_err();
    assert!(range.contains("volume 3 is outside 0..=2"), "{range}");

    let entry = client
        .try_call(
            "write_notes",
            json!({"pattern": 5, "channel": 1, "notes": [
                {"start": 0, "length": 24, "key": 60},
                {"start": 24, "length": 0, "key": 60}
            ]}),
        )
        .unwrap_err();
    assert!(entry.contains("notes[1]: length"), "{entry}");

    let field = client
        .try_call("set_tempo", json!({"tempo": 120}))
        .unwrap_err();
    assert!(
        field.contains("set_tempo: unknown field `tempo`"),
        "{field}"
    );

    let tool = client.try_call("set_chanel", json!({})).unwrap_err();
    assert!(tool.contains("did you mean set_channel"), "{tool}");
}

#[test]
fn edits_read_back_the_state_they_left() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let tempo = client.call("set_tempo", json!({"bpm": 121.0}));
    assert_eq!(tempo["state"]["tempo_bpm"], 121.0, "{tempo}");

    let channel = client.call(
        "set_channel",
        json!({"channel": 2, "setting": {"setting": "pan", "value": -0.5}}),
    );
    assert_eq!(channel["state"]["id"], 2, "{channel}");
    assert_eq!(channel["state"]["pan"], -0.5, "{channel}");

    let created = client.call(
        "create_pattern",
        json!({"name": "Read", "length_steps": 32}),
    );
    let pattern = created["pattern"].as_u64().unwrap();
    assert_eq!(created["state"]["length"], 768, "{created}");

    let steps = client.call(
        "set_steps",
        json!({"pattern": pattern, "channel": 1, "steps": [true, false, true, false]}),
    );
    assert_eq!(steps["state"]["lane"]["notes"], 2, "{steps}");
    assert_eq!(steps["state"]["pattern"], pattern, "{steps}");

    let cleared = client.call("clear_notes", json!({"pattern": pattern, "channel": 1}));
    assert!(cleared["state"]["lane"].is_null(), "{cleared}");

    let track = client.call("add_playlist_track", json!({"name": "Lead"}));
    let track_id = track["track"].as_u64().unwrap();
    assert_eq!(track["state"]["name"], "Lead", "{track}");
    let placed = client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track_id, "pattern": pattern, "start": 384}]}),
    );
    assert_eq!(placed["state"]["clips"][0]["start"], 384, "{placed}");
    let clip = placed["clips"][0].as_u64().unwrap();
    let moved = client.call(
        "move_clips",
        json!({"moves": [{"clip": clip, "start": 768}]}),
    );
    assert_eq!(moved["state"]["clips"][0]["start"], 768, "{moved}");
    let resized = client.call(
        "resize_clips",
        json!({"resizes": [{"clip": clip, "length": 1536}]}),
    );
    assert_eq!(resized["state"]["clips"][0]["length"], 1536, "{resized}");
    assert_eq!(resized["state"]["clips"][0]["start"], 768, "{resized}");

    let effect = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.delay"}),
    );
    let slot = effect["slot"].as_u64().unwrap();
    assert_eq!(effect["state"]["effects"][0]["slot"], slot, "{effect}");
    let mix = client.call(
        "set_effect",
        json!({"slot": slot, "setting": {"setting": "mix", "value": 0.25}}),
    );
    assert_eq!(mix["state"]["effect"]["mix"], 0.25, "{mix}");
    assert_eq!(mix["state"]["mixer_track"], 1, "{mix}");
    let removed = client.call("remove_effect", json!({"slot": slot}));
    assert_eq!(removed["state"]["index"], 1, "{removed}");
    assert_eq!(removed["state"]["effects"], json!([]), "{removed}");

    let mixer = client.call(
        "set_mixer_track",
        json!({"track": 0, "setting": {"setting": "volume", "value": 0.5}}),
    );
    assert_eq!(mixer["state"]["volume"], 0.5, "{mixer}");

    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "tempo"},
               "points": [{"time": 0, "value": 0.0}, {"time": 384, "value": 1.0}],
               "place": {"track": track_id, "start": 0}}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    assert_eq!(automation["state"]["clip"]["start"], 0, "{automation}");

    // A pattern envelope, FL's event editor data: no clip, plays with the
    // pattern.
    let channel = client.call("project_snapshot", json!({}))["channels"][0]["id"].clone();
    let events = client.call(
        "create_automation",
        json!({"target": {"target": "channel_pan", "channel": channel},
               "points": [{"time": 0, "value": 0.0}, {"time": 96, "value": 1.0}],
               "pattern": pattern}),
    );
    assert_eq!(
        events["state"]["automation"]["pattern"], pattern,
        "{events}"
    );
    assert!(events["state"]["clip"].is_null(), "{events}");
    let both = client.try_call(
        "create_automation",
        json!({"target": {"target": "channel_pan", "channel": channel},
               "points": [{"time": 0, "value": 0.0}, {"time": 96, "value": 1.0}],
               "pattern": pattern, "place": {"track": track_id, "start": 0}}),
    );
    assert!(both.unwrap_err().contains("not both"));

    // The envelope goes with its pattern, and undo brings both back.
    let owned = |client: &mut Client| {
        let snapshot = client.call("project_snapshot", json!({}));
        snapshot["automation"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|envelope| envelope["pattern"] == pattern)
            .count()
    };
    assert_eq!(owned(&mut client), 1);
    let deleted = client.call("delete_pattern", json!({"pattern": pattern}));
    assert!(deleted.get("state").is_none(), "{deleted}");
    assert_eq!(owned(&mut client), 0);
    client.call("undo", json!({}));
    assert_eq!(owned(&mut client), 1);
}

#[test]
fn moves_read_back_order_and_chain() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let pattern = client.call("create_pattern", json!({"name": "Second"}))["pattern"]
        .as_u64()
        .unwrap();
    let moved = client.call("move_pattern", json!({"pattern": pattern, "to": 0}));
    assert_eq!(moved["state"]["patterns"][0], pattern, "{moved}");

    let first = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.delay"}),
    );
    client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.eq"}),
    );
    let slot = first["slot"].as_u64().unwrap();
    let chain = client.call("move_effect", json!({"slot": slot, "index": 1}));
    assert_eq!(chain["state"]["index"], 2, "{chain}");
    assert_eq!(chain["state"]["effects"][1]["slot"], slot, "{chain}");
}

#[test]
fn shift_gate_preset_chops_a_held_note() {
    const SHIFT: &str = "openstudio.shift";
    const VOLUME_SHAPE: u32 = 2;
    // Custom, Open, Gate 2, Gate 4: four gates per bar, open for half a beat.
    const GATE_4: f64 = 3.0;
    const BEAT_FRAMES: usize = 24_000;

    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Held A.wav", 440.0, 3.0, 0.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let channel = client.call("add_sampler_channel", json!({"sample": tone}))["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": BAR_TICKS, "key": 60}]}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let mixer = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
        .as_u64()
        .unwrap();
    let slot = client.call("add_effect", json!({"track": mixer, "processor": SHIFT}))["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": VOLUME_SHAPE, "value": GATE_4}),
    );
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let shape = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == VOLUME_SHAPE)
        .unwrap();
    assert_eq!(shape["display"], "Gate 4", "{shape}");

    let wav = sandbox.path("gated.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let mut reader = hound::WavReader::open(&wav).unwrap();
    let channels = usize::from(reader.spec().channels);
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();
    let left: Vec<f32> = samples.chunks(channels).map(|frame| frame[0]).collect();
    let rms = |from: usize, to: usize| {
        let window = &left[from..to];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    // Beats 1 to 3 of the held note: loud first half, near silence after.
    let margin = BEAT_FRAMES / 16;
    for beat in 1..4 {
        let start = beat * BEAT_FRAMES;
        let half = start + BEAT_FRAMES / 2;
        let open = rms(start + margin, half - margin);
        let closed = rms(half + margin, start + BEAT_FRAMES - margin);
        assert!(open > 0.01, "beat {beat}: open rms {open}");
        assert!(
            closed < open * 0.01,
            "beat {beat}: closed {closed} vs open {open}"
        );
    }
}

/// The left channel of a rendered 16-bit WAV.
fn left_channel(wav: &std::path::Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(wav).unwrap();
    let channels = usize::from(reader.spec().channels);
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();
    samples.chunks(channels).map(|frame| frame[0]).collect()
}

#[test]
fn shift_step_gate_follows_its_steps() {
    const SHIFT: &str = "openstudio.shift";
    const GATE: u32 = 72;
    // Step n On is id 80 + 2(n-1).
    const STEP_2_ON: u32 = 82;
    // A 1/16 step at 120 BPM and 48 kHz.
    const STEP_FRAMES: usize = 6_000;

    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Held A.wav", 440.0, 3.0, 0.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let channel = client.call("add_sampler_channel", json!({"sample": tone}))["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": BAR_TICKS, "key": 60}]}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let mixer = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
        .as_u64()
        .unwrap();
    let slot = client.call("add_effect", json!({"track": mixer, "processor": SHIFT}))["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    for (param, value) in [(GATE, 1.0), (STEP_2_ON, 1.0)] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let step = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == STEP_2_ON)
        .unwrap();
    assert_eq!(step["name"], "Step 2 On", "{step}");

    let wav = sandbox.path("stepped.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let left = left_channel(&wav);
    let rms = |step: usize| {
        let margin = STEP_FRAMES / 8;
        let window = &left[step * STEP_FRAMES + margin..(step + 1) * STEP_FRAMES - margin];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    // Default pattern: odd steps closed. Step 2 is now open too.
    let open = rms(0);
    assert!(open > 0.01, "open rms {open}");
    for (step, expect_open) in [(1, true), (2, true), (3, false), (4, true), (5, false)] {
        let level = rms(step);
        if expect_open {
            assert!(level > open * 0.5, "step {step}: {level} vs {open}");
        } else {
            assert!(level < open * 0.01, "step {step}: {level} vs {open}");
        }
    }
}

#[test]
fn slicer_chop_mode_and_slice_formant_set_over_mcp() {
    const CHOP_MODE: u32 = 261;
    const SLICE_1_PITCH: u32 = 5;
    // Slice n Formant is id 263 + 2(n-1).
    const SLICE_1_FORMANT: u32 = 263;

    let sandbox = Sandbox::new();
    let clicks = sandbox.write_clicks("Chant 120.wav", 2.0, 0.5);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let slicer = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.slicer"}),
    )["channel"]
        .as_u64()
        .unwrap();
    client.call(
        "load_slicer_loop",
        json!({"channel": slicer, "sample": clicks}),
    );
    let owner = json!({"owner": "channel", "channel": slicer});
    for (param, value) in [
        (CHOP_MODE, 1.0),
        (SLICE_1_PITCH, -5.0),
        (SLICE_1_FORMANT, -3.0),
    ] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let name = |id: u32| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["id"] == id)
            .unwrap()["name"]
            .clone()
    };
    assert_eq!(name(CHOP_MODE), "Chop Mode");
    assert_eq!(name(SLICE_1_FORMANT), "Slice 1 Formant");

    client.call(
        "dump_slices",
        json!({"pattern": pattern, "channel": slicer}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("chopped.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(left_channel(&wav).iter().all(|sample| sample.is_finite()));
}

#[test]
fn prism_wavetable_synth_renders_written_notes() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let processors = client.call("list_processors", json!({}));
    assert!(
        processors.to_string().contains("openstudio.prism"),
        "{processors}"
    );
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism", "name": "Prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let list = params["params"]
        .as_array()
        .unwrap_or_else(|| panic!("{params}"));
    let table = list
        .iter()
        .find(|param| param["name"] == "A Table")
        .unwrap_or_else(|| panic!("{params}"));
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": table["id"], "value": 3.0}),
    );
    assert_eq!(set["state"]["param"]["value"], 3.0, "{set}");

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Prism", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 57},
            {"start": 0, "length": 192, "key": 64},
            {"start": 192, "length": 192, "key": 60}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("prism.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(rendered["peak"].as_f64().unwrap() > 0.01, "{rendered}");
}

/// The flagship Prism blocks are plain parameters: oscillator C, a macro,
/// a label-valued filter type and the Hyper effect set by name, and the
/// patch still renders.
#[test]
fn prism_flagship_params_set_by_name_and_render() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism", "name": "Prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let list = params["params"]
        .as_array()
        .unwrap_or_else(|| panic!("{params}"));
    assert_eq!(list.len(), 370, "{params}");
    let id = |name: &str| {
        list.iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))["id"]
            .clone()
    };
    assert_eq!(id("C On"), json!(143));
    assert_eq!(id("Distortion Mode"), json!(367));
    for (name, value) in [
        ("A On", json!(0.0)),
        ("C On", json!(1.0)),
        ("C Unison", json!(5.0)),
        ("C Warp Mode", json!("PWM")),
        ("Macro 1", json!(0.5)),
        ("F1 Type", json!("Formant")),
        ("Hyper On", json!(1.0)),
    ] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id(name), "value": value}),
        );
        assert!(set["state"]["param"]["value"].is_number(), "{name}: {set}");
    }
    let pattern = client.call(
        "create_pattern",
        json!({"name": "Prism", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 60}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("prism-flagship.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
}

/// Rage presets on Prism render a phrase: a legato glide lead over
/// overlapping notes, a gated chord stack and a pitch-bend stab.
#[test]
fn prism_rage_presets_render_a_phrase() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let pattern = client.call(
        "create_pattern",
        json!({"name": "Rage", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    /// Start and length in ticks, then the key.
    type Notes = &'static [(u64, u64, u8)];
    let parts: [(&str, Notes); 3] = [
        (
            "Scorch Glide Lead",
            &[(0, 120, 67), (96, 120, 70), (192, 192, 74)],
        ),
        (
            "Sixteenth Gate Stack",
            &[(0, 384, 55), (0, 384, 58), (0, 384, 62)],
        ),
        ("Dive Hook Stab", &[(0, 48, 43), (192, 48, 46)]),
    ];
    for (name, notes) in parts {
        let channel = client.call(
            "add_instrument_channel",
            json!({"processor": "openstudio.prism",
                   "preset": format!("Instruments/Prism/{name}")}),
        )["channel"]
            .as_u64()
            .unwrap();
        let notes: Vec<_> = notes
            .iter()
            .map(|(start, length, key)| json!({"start": start, "length": length, "key": key}))
            .collect();
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel, "notes": notes}),
        );
    }
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("rage.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let peak = rendered["peak"].as_f64().unwrap();
    assert!((0.01..1.0).contains(&peak), "{rendered}");
    assert!(left_channel(&wav).iter().all(|sample| sample.is_finite()));
}

#[test]
fn prism_imports_a_wavetable_per_oscillator() {
    let sandbox = Sandbox::new();
    let table = sandbox.write_tone("Growl.wav", 220.0, 0.2, 1.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism", "name": "Prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let wavetable = |oscillator: &str, file: serde_json::Value| {
        json!({"channel": channel, "setting": {"setting": "prism_wavetable",
               "value": {"oscillator": oscillator, "file": file}}})
    };
    let source = |client: &mut Client| {
        let snapshot = client.call("project_snapshot", json!({}));
        snapshot["channels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == channel)
            .unwrap()["source"]
            .clone()
    };
    client.call("set_channel", wavetable("b", json!(table)));
    let loaded = source(&mut client);
    assert_eq!(loaded["layers"], json!([null, "Growl.wav"]), "{loaded}");

    // Loading selects B's Imported table and leaves A alone.
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let value = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name}: {params}"))["value"]
            .clone()
    };
    assert_eq!(value("B Table"), json!(10.0));
    assert_eq!(value("A Table"), json!(0.0));

    // Bad files and other instruments fail with the reason.
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 220.0, 0.1, 1.0);
    let rejected = client.try_call("set_channel", wavetable("a", json!(outside)));
    assert!(rejected.unwrap_err().contains("outside the library"));
    let text = sandbox.lib().join("notes.wav");
    std::fs::write(&text, "not audio").unwrap();
    let broken = client.try_call("set_channel", wavetable("a", json!(text)));
    assert!(broken.unwrap_err().contains("wavetable"), "broken file");
    let synth = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let not_prism = client.try_call(
        "set_channel",
        json!({"channel": synth, "setting": {"setting": "prism_wavetable",
               "value": {"oscillator": "a", "file": null}}}),
    );
    assert!(not_prism.unwrap_err().contains("not a Prism"));

    // Both, then clearing B.
    client.call("set_channel", wavetable("both", json!(table)));
    assert_eq!(
        source(&mut client)["layers"],
        json!(["Growl.wav", "Growl.wav"])
    );
    client.call("set_channel", wavetable("b", json!(null)));
    assert_eq!(source(&mut client)["layers"], json!(["Growl.wav", null]));

    let pattern = client.call("create_pattern", json!({"name": "Prism"}))["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 57}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("prism-table.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
}

#[test]
fn stack_arpeggiates_a_written_chord_into_a_headless_render() {
    const STACK: &str = "openstudio.stack";
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);

    let instruments = client.call("list_processors", json!({"kind": "instrument"}));
    assert!(
        instruments["processors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|processor| processor["id"] == STACK),
        "{instruments}"
    );
    let params = client.call("get_processor_params", json!({"processor": STACK}));
    let param = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .as_u64()
            .unwrap()
    };
    let (arp_on, arp_octaves) = (param("Arp On"), param("Arp Octaves"));

    client.call("set_tempo", json!({"bpm": 138.0}));
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": STACK, "name": "Stack"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    for (param, value) in [(arp_on, 1.0), (arp_octaves, 2.0)] {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
    }
    let read = client.call("get_processor_params", json!({"owner": owner}));
    let arp = read["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Arp On")
        .unwrap();
    assert_eq!(arp["value"], 1.0, "{read}");

    let pattern =
        client.call("create_pattern", json!({"name": "Arp", "length_steps": 16}))["pattern"]
            .as_u64()
            .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": BAR_TICKS, "key": 57},
            {"start": 0, "length": BAR_TICKS, "key": 60},
            {"start": 0, "length": BAR_TICKS, "key": 64}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );

    let wav = sandbox.path("stack.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(rendered["peak"].as_f64().unwrap() > 0.01, "{rendered}");
    assert!(wav.is_file());
}

#[test]
fn atlas_loads_a_library_sfz_and_renders_it() {
    let sandbox = Sandbox::new();
    let kit = sandbox.lib().join("Atlas Kit");
    std::fs::create_dir_all(&kit).unwrap();
    common::write_tone(&kit.join("low tone.wav"), 220.0, 1.0, 0.5);
    common::write_tone(&kit.join("high.wav"), 880.0, 1.0, 0.5);
    let sfz = kit.join("kit.sfz");
    std::fs::write(
        &sfz,
        "<group> ampeg_release=0.2\n\
         <region> sample=low tone.wav hikey=59 pitch_keycenter=57\n\
         <region> sample=high.wav lokey=60 pitch_keycenter=81\n",
    )
    .unwrap();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);

    let processors = client.call("list_processors", json!({"kind": "instrument"}));
    assert!(
        processors.to_string().contains("openstudio.atlas"),
        "{processors}"
    );
    let listed = client.call("browse_library", json!({"path": kit}));
    let entry = listed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "kit.sfz")
        .cloned()
        .unwrap_or_else(|| panic!("kit.sfz not listed: {listed}"));
    assert_eq!(entry["kind"], "patch");

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.atlas", "name": "Atlas"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let layer = |patch: serde_json::Value| json!({"channel": channel, "setting": {"setting": "atlas_layer", "value": {"layer": 0, "patch": patch}}});
    client.call("set_channel", layer(json!({"kind": "file", "path": sfz})));
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "atlas_layer",
               "value": {"layer": 1, "patch": {"kind": "builtin", "name": "Soft Pad"}}}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let source = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == channel)
        .unwrap()["source"]
        .clone();
    assert_eq!(source["processor"], "openstudio.atlas");
    assert_eq!(
        source["layers"],
        json!(["kit.sfz", "Soft Pad", null, null]),
        "{source}"
    );

    // Bad patches fail the command with the reason.
    let unknown = client.try_call(
        "set_channel",
        layer(json!({"kind": "builtin", "name": "Nope"})),
    );
    assert!(unknown.unwrap_err().contains("Glass Keys"));
    let outside = sandbox.path("outside.sfz");
    std::fs::write(&outside, "<region> sample=x.wav").unwrap();
    let rejected = client.try_call(
        "set_channel",
        layer(json!({"kind": "file", "path": outside})),
    );
    assert!(rejected.unwrap_err().contains("outside the library"));
    let broken = kit.join("broken.sfz");
    std::fs::write(&broken, "<region> sample=missing.wav").unwrap();
    let missing = client.try_call(
        "set_channel",
        layer(json!({"kind": "file", "path": broken})),
    );
    assert!(missing.unwrap_err().contains("missing.wav"));
    let range = client.try_call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "atlas_layer",
               "value": {"layer": 4, "patch": null}}}),
    );
    assert!(range.unwrap_err().contains("layer 4"));
    let first = snapshot["channels"][0]["id"].as_u64().unwrap();
    let not_atlas = client.try_call(
        "set_channel",
        json!({"channel": first, "setting": {"setting": "atlas_layer",
               "value": {"layer": 0, "patch": null}}}),
    );
    assert!(not_atlas.unwrap_err().contains("not an Atlas"));

    // Notes on both zones, placed and rendered.
    let pattern = client.call("create_pattern", json!({"name": "Atlas"}))["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 57},
            {"start": 192, "length": 192, "key": 81}
        ]}),
    );
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("atlas.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(rendered["peak"].as_f64().unwrap() > 0.01, "{rendered}");
}

#[test]
fn midi_files_and_controller_links_work_headless() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    client.call(
        "write_notes",
        json!({"pattern": 5, "channel": 1, "notes": [
            {"start": 0, "length": 96, "key": 60, "velocity": 0.5},
            {"start": 96, "length": 48, "key": 64, "velocity": 1.0}
        ]}),
    );
    client.call("set_tempo", json!({"bpm": 128}));

    // Export one pattern, then the (empty) arrangement.
    let pattern_file = sandbox.path("pattern.mid");
    let exported = client.call("export_midi", json!({"path": pattern_file, "pattern": 5}));
    assert_eq!(exported["notes"], 2);
    assert_eq!(exported["tracks"], 1);
    let song_file = sandbox.path("song.mid");
    let song = client.call("export_midi", json!({"path": song_file}));
    assert_eq!(song["notes"], 0);
    let wrong = client
        .try_call("export_midi", json!({"path": sandbox.path("x.wav")}))
        .unwrap_err();
    assert!(wrong.contains("must end in .mid"), "{wrong}");

    // Import into new channels: one per track, tempo from the file.
    client.call("set_tempo", json!({"bpm": 90}));
    let imported = client.call("import_midi", json!({"path": pattern_file}));
    let result = &imported;
    assert_eq!(result["notes"], 2);
    assert_eq!(result["channels"].as_array().unwrap().len(), 1);
    assert!((result["tempo_bpm"].as_f64().unwrap() - 128.0).abs() < 0.01);
    let new_pattern = result["pattern"].as_u64().unwrap();
    let detail = client.call("get_pattern", json!({"pattern": new_pattern}));
    let notes = detail["lanes"][0]["notes"].as_array().unwrap();
    assert_eq!(notes[1]["start"], 96);
    assert_eq!(notes[1]["length"], 48);
    assert_eq!(notes[1]["key"], 64);

    // Export puts notes where playback starts them: half a step of swing on
    // the off-beat step, then half a step of time shift.
    client.call(
        "write_notes",
        json!({"pattern": new_pattern, "channel": result["channels"][0], "mode": "replace_lane",
               "notes": [{"start": 0, "length": 24, "key": 60},
                         {"start": 24, "length": 24, "key": 60}]}),
    );
    client.call("set_swing", json!({"amount": 1.0}));
    client.call(
        "set_channel",
        json!({"channel": result["channels"][0],
               "setting": {"setting": "time_shift", "value": 0.5}}),
    );
    let swung_file = sandbox.path("swung.mid");
    client.call(
        "export_midi",
        json!({"path": swung_file, "pattern": new_pattern}),
    );
    let swung = client.call("import_midi", json!({"path": swung_file}));
    let detail = client.call("get_pattern", json!({"pattern": swung["pattern"]}));
    let starts: Vec<_> = detail["lanes"][0]["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["start"].as_u64().unwrap())
        .collect();
    assert_eq!(starts, vec![12, 48], "{detail}");

    // Import into one channel's piano roll.
    let into = client.call(
        "import_midi",
        json!({"path": pattern_file, "channel": 2, "pattern": 5}),
    );
    assert_eq!(into["channels"], json!([2]));
    let missing = client
        .try_call("import_midi", json!({"path": sandbox.path("none.mid")}))
        .unwrap_err();
    assert!(missing.contains("file does not exist"), "{missing}");

    // Controller links are project data and work without the app.
    client.call(
        "link_controller",
        json!({"cc": 7, "target": {"target": "channel_volume", "channel": 1}}),
    );
    client.call(
        "link_controller",
        json!({"cc": 10, "midi_channel": 3, "target": {"target": "tempo"}}),
    );
    let links = client.call("list_controller_links", json!({}));
    let links = links["links"].as_array().unwrap();
    assert_eq!(links.len(), 2);
    assert_eq!(links[1]["midi_channel"], 3);
    assert_eq!(links[0]["target_exists"], true);
    let bad = client
        .try_call(
            "link_controller",
            json!({"cc": 200, "target": {"target": "tempo"}}),
        )
        .unwrap_err();
    assert!(bad.contains("controller number 200"), "{bad}");
    client.call("unlink_controller", json!({"cc": 10, "midi_channel": 3}));
    let none = client
        .try_call("unlink_controller", json!({"cc": 10}))
        .unwrap_err();
    assert!(none.contains("no controller link"), "{none}");

    // Remote control settings, note and pitch bend sources, sends and
    // transport buttons.
    client.call(
        "link_controller",
        json!({"cc": 36, "source": "note", "midi_channel": 9,
               "target": {"target": "mixer_send", "track": 1, "to": 2},
               "min": 0.25, "max": 0.75, "curve": "log", "pickup": true, "feedback": true}),
    );
    client.call(
        "link_controller",
        json!({"cc": 20, "target": {"target": "transport_play"},
               "encoder": "twos_complement"}),
    );
    client.call(
        "link_controller",
        json!({"cc": 0, "source": "pitch_bend", "target": {"target": "mixer_pan", "track": 0},
               "curve": "inverted"}),
    );
    let links = client.call("list_controller_links", json!({}));
    let links = links["links"].as_array().unwrap();
    assert_eq!(links.len(), 4);
    let note = &links[1];
    assert_eq!(note["source"], "note");
    assert_eq!(
        note["target"],
        json!({"target": "mixer_send", "track": 1, "to": 2})
    );
    assert_eq!(note["min"], 0.25);
    assert_eq!(note["curve"], "log");
    assert_eq!(note["pickup"], true);
    assert_eq!(note["feedback"], true);
    assert_eq!(links[0]["feedback"], false, "feedback is off by default");
    assert_eq!(links[2]["encoder"], "twos_complement");
    assert_eq!(links[3]["source"], "pitch_bend");
    let bad = client
        .try_call(
            "link_controller",
            json!({"cc": 1, "source": "note", "encoder": "binary_offset",
                   "target": {"target": "tempo"}}),
        )
        .unwrap_err();
    assert!(bad.contains("link settings out of range"), "{bad}");
    let bad = client
        .try_call(
            "link_controller",
            json!({"cc": 21, "target": {"target": "transport_stop"}, "feedback": true}),
        )
        .unwrap_err();
    assert!(bad.contains("transport targets take no feedback"), "{bad}");
    client.call(
        "unlink_controller",
        json!({"cc": 0, "source": "pitch_bend"}),
    );

    // Links and their settings survive save and open.
    let project = sandbox.path("links.osp");
    client.call("save_project", json!({"path": project}));
    client.call("open_project", json!({"path": project}));
    let links = client.call("list_controller_links", json!({}));
    let links = links["links"].as_array().unwrap();
    assert_eq!(links.len(), 3);
    assert_eq!(links[1]["max"], 0.75);
    assert_eq!(
        links[1]["feedback"], true,
        "feedback survives save and open"
    );

    let live = client
        .try_call("dump_score_log", json!({"minutes": 5}))
        .unwrap_err();
    assert!(live.starts_with("live_only"), "{live}");
}

#[test]
fn slicer_and_drum_pads_load_samples_and_dump_slices() {
    let sandbox = Sandbox::new();
    let clicks = sandbox.write_clicks("Clicks 120.wav", 2.0, 0.5);
    let snare = sandbox.write_tone("Snare.wav", 200.0, 0.3, 20.0);
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 440.0, 0.2, 5.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();

    let slicer = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.slicer", "name": "Break"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let loaded = client.call(
        "load_slicer_loop",
        json!({"channel": slicer, "sample": clicks}),
    );
    let starts = loaded["starts_secs"].as_array().unwrap();
    assert_eq!(starts.len(), 4, "{loaded}");
    assert_eq!(loaded["state"]["id"], slicer, "readback: {loaded}");
    let grid = client.call(
        "load_slicer_loop",
        json!({"channel": slicer, "sample": clicks, "slicing": {"mode": "grid", "slices": 8}}),
    );
    assert_eq!(grid["starts_secs"].as_array().unwrap().len(), 8);
    let dumped = client.call(
        "dump_slices",
        json!({"pattern": pattern, "channel": slicer}),
    );
    assert_eq!(dumped["notes"].as_array().unwrap().len(), 8, "{dumped}");
    assert_eq!(dumped["state"]["pattern"], pattern, "readback: {dumped}");
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    let notes = detail["lanes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|lane| lane["channel"] == slicer)
        .unwrap()["notes"]
        .clone();
    // Eight grid slices over two seconds at 120 BPM: 48 ticks apart.
    for (index, note) in notes.as_array().unwrap().iter().enumerate() {
        assert_eq!(note["start"], index as u64 * 48, "{note}");
        assert_eq!(note["key"], 60 + index as u64);
    }
    // Half beats at 120 BPM: a quarter second each.
    let beats = client.call(
        "load_slicer_loop",
        json!({"channel": slicer, "slicing": {"mode": "beats", "beats": 0.5, "bpm": 120}}),
    );
    assert_eq!(beats["starts_secs"][1], 0.25, "{beats}");
    assert_eq!(beats["bpm"], 120.0, "{beats}");
    let markers = client.call(
        "load_slicer_loop",
        json!({"channel": slicer,
               "slicing": {"mode": "markers", "starts_secs": [0.0, 0.3, 0.5, 1.0, 1.5]}}),
    );
    assert_eq!(
        markers["state"]["slices_secs"],
        json!([0.0, 0.3, 0.5, 1.0, 1.5]),
        "{markers}"
    );
    let shuffled = client.call(
        "dump_slices",
        json!({"pattern": pattern, "channel": slicer, "shuffle": 5}),
    );
    assert_eq!(shuffled["notes"].as_array().unwrap().len(), 5, "{shuffled}");
    let outside_loop = client.try_call(
        "load_slicer_loop",
        json!({"channel": slicer, "slicing": {"mode": "markers", "starts_secs": [5.0]}}),
    );
    assert!(outside_loop.unwrap_err().contains("outside the loop"));

    let pads = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.pads"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pad = client.call(
        "load_drum_pad",
        json!({"channel": pads, "pad": 1, "sample": snare}),
    );
    assert_eq!(pad["state"]["id"], pads, "readback: {pad}");
    client.call(
        "load_drum_pad",
        json!({"channel": pads, "pad": 1, "sample": snare, "layer": 1}),
    );
    let refused = client.try_call(
        "load_drum_pad",
        json!({"channel": pads, "pad": 1, "sample": snare, "layer": 3}),
    );
    assert!(refused.unwrap_err().contains("layer 3"));
    let outside = client.try_call(
        "load_drum_pad",
        json!({"channel": pads, "pad": 0, "sample": outside}),
    );
    assert!(outside.unwrap_err().contains("outside the library"));
    let grain = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.grain"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let loaded = client.call(
        "load_grain_sample",
        json!({"channel": grain, "sample": snare}),
    );
    assert_eq!(loaded["state"]["id"], grain, "readback: {loaded}");
    let not_grain = client.try_call(
        "load_grain_sample",
        json!({"channel": pads, "sample": snare}),
    );
    assert!(
        not_grain
            .unwrap_err()
            .contains("not played by the openstudio.grain or openstudio.filament instrument")
    );
    let wrong = client.try_call("dump_slices", json!({"pattern": pattern, "channel": pads}));
    assert!(
        wrong
            .unwrap_err()
            .contains("not played by the openstudio.slicer instrument")
    );
}

#[test]
fn filament_resynthesizes_a_loaded_file_headless() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let tone = sandbox.write_tone("tone.wav", 330.0, 0.5, 0.0);
    let mut client = Client::spawn(&sandbox);
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.filament", "preset": "Instruments/Filament/Frozen Choir"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let shown = |client: &mut Client, name: &str| {
        let params = client.call("get_processor_params", json!({"owner": owner}));
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {params}"))
            .clone()
    };
    assert_eq!(shown(&mut client, "Source")["display"], "Choir");
    client.call(
        "load_grain_sample",
        json!({"channel": channel, "sample": tone}),
    );
    // The file plays at once, and the preset's other settings stay.
    assert_eq!(shown(&mut client, "Source")["display"], "File");
    assert_eq!(shown(&mut client, "Freeze")["value"], 1.0);
    let position = shown(&mut client, "Scan Position")["id"].clone();
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": position, "value": 0.5}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.5, "{set}");
    // A file that is no picture, whatever its name, is refused.
    let broken = sandbox.path("lib").join("broken.png");
    std::fs::write(&broken, b"not a picture").unwrap();
    let refused = client.try_call(
        "load_grain_sample",
        json!({"channel": channel, "sample": broken}),
    );
    assert!(refused.unwrap_err().contains("could not be analyzed"));

    let pattern = client.call("create_pattern", json!({"name": "Held"}))["pattern"].clone();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 57}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let rendered = client.call("render_wav", json!({"path": sandbox.path("filament.wav")}));
    assert_eq!(rendered["silent"], false, "{rendered}");
}

#[test]
fn packages_and_templates_work_headless() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let tone = sandbox.write_tone("tone.wav", 220.0, 0.5, 4.0);
    let mut client = Client::spawn(&sandbox);

    let templates = client.call("list_templates", json!({}));
    let builtin = templates["builtin"].as_array().unwrap();
    assert_eq!(builtin.len(), 5, "{templates}");
    assert_eq!(builtin[3]["id"], "house", "{templates}");
    assert_eq!(templates["user"], json!([]), "{templates}");
    client.call(
        "new_from_template",
        json!({"template": {"kind": "builtin", "name": "trap"}}),
    );
    let info = client.call("project_info", json!({}));
    assert!(
        (info["tempo_bpm"].as_f64().unwrap() - 140.0).abs() < 0.01,
        "{info}"
    );
    client.call("add_sampler_channel", json!({"sample": tone}));

    // Package the project with its sample.
    let zip = sandbox.path("song.zip");
    let exported = client.call("export_package", json!({"path": zip}));
    assert_eq!(exported["files"], 1, "{exported}");
    assert_eq!(exported["missing"], json!([]), "{exported}");
    let wrong = client
        .try_call("export_package", json!({"path": sandbox.path("song.osp")}))
        .unwrap_err();
    assert!(wrong.contains("must end in .zip"), "{wrong}");

    // Save as a template; the project keeps its unsaved state.
    let saved = client.call("save_template", json!({"name": "Mine"}));
    assert_eq!(
        saved["path"],
        json!(sandbox.config().join("templates").join("Mine.osp")),
        "{saved}"
    );
    let bad = client
        .try_call("save_template", json!({"name": "../escape"}))
        .unwrap_err();
    assert!(bad.contains("template name"), "{bad}");
    let unsaved = client
        .try_call("open_package", json!({"path": zip}))
        .unwrap_err();
    assert!(unsaved.contains("unsaved"), "{unsaved}");
    client.call("save_project", json!({"path": sandbox.path("song.osp")}));

    // Open the package into its own folder; the sample comes from there.
    let unpacked = sandbox.path("unpacked");
    let opened = client.call("open_package", json!({"path": zip, "dir": unpacked}));
    assert_eq!(opened["path"], json!(unpacked.join("song.osp")), "{opened}");
    assert_eq!(opened["missing_samples"], json!([]), "{opened}");
    // The original sample is gone; the render still plays the packaged one.
    std::fs::remove_file(&tone).unwrap();
    let rendered = client.call("render_wav", json!({"path": sandbox.path("unpacked.wav")}));
    assert_eq!(rendered["skipped_samples"], json!([]), "{rendered}");
    assert_eq!(rendered["silent"], false, "{rendered}");
    let relative = client
        .try_call("open_package", json!({"path": "song.zip"}))
        .unwrap_err();
    assert!(relative.contains("absolute"), "{relative}");

    // The user template is listed and opens.
    let templates = client.call("list_templates", json!({}));
    assert_eq!(templates["user"], json!(["Mine"]), "{templates}");
    client.call(
        "new_from_template",
        json!({"template": {"kind": "user", "name": "Mine"}}),
    );
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["path"], json!(null), "{status}");
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(
        snapshot["channels"].as_array().unwrap().len(),
        3,
        "{snapshot}"
    );
}

/// Frames per beat at 120 BPM and 48 kHz.
const BEAT_FRAMES: usize = 24_000;
const COMPRESSOR: &str = "openstudio.compressor";
/// Compressor parameter ids: threshold, ratio, attack, release, sidechain.
const THRESHOLD: u32 = 0;
const RATIO: u32 = 1;
const ATTACK: u32 = 2;
const RELEASE: u32 = 3;
const SIDECHAIN: u32 = 7;

/// A held pad on one insert and a kick on every beat on another. The kick
/// insert routes to a silent bus, so only a sidechain send can let it be
/// heard. Returns the pad and kick mixer tracks.
fn pad_and_kick(sandbox: &Sandbox, client: &mut Client) -> (u64, u64) {
    let pad = sandbox.write_tone("Pad A.wav", 220.0, 3.0, 0.0);
    let kick = sandbox.write_tone("Kick 01.wav", 55.0, 0.4, 12.0);
    sandbox.write_library_config();
    client.call("set_tempo", json!({"bpm": 120.0}));
    let channel = |client: &mut Client, sample: &std::path::Path| {
        client.call("add_sampler_channel", json!({"sample": sample}))["channel"]
            .as_u64()
            .unwrap()
    };
    let (pad_channel, kick_channel) = (channel(client, &pad), channel(client, &kick));
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": pad_channel,
               "notes": [{"start": 0, "length": BAR_TICKS, "key": 60}]}),
    );
    let beats: Vec<_> = (0..4)
        .map(|beat| json!({"start": beat * 96, "length": 24, "key": 60}))
        .collect();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": kick_channel, "notes": beats}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let assign = |client: &mut Client, channel: u64| {
        client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
            .as_u64()
            .unwrap()
    };
    let (pad_track, kick_track) = (assign(client, pad_channel), assign(client, kick_channel));
    let silent = kick_track + 1;
    client.call(
        "set_mixer_track",
        json!({"track": silent, "setting": {"setting": "volume", "value": 0.0}}),
    );
    client.call(
        "set_mixer_track",
        json!({"track": kick_track, "setting": {"setting": "route_to", "value": silent}}),
    );
    (pad_track, kick_track)
}

/// Renders and returns the left channel.
fn render_left(sandbox: &Sandbox, client: &mut Client, name: &str) -> Vec<f32> {
    let wav = sandbox.path(name);
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let mut reader = hound::WavReader::open(&wav).unwrap();
    let channels = usize::from(reader.spec().channels);
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();
    samples.chunks(channels).map(|frame| frame[0]).collect()
}

/// Pad level just after each of beats 1 to 3 over its level just before the
/// next beat, as the worst (largest) ratio.
fn duck_ratio(left: &[f32]) -> f32 {
    let rms = |from: usize, to: usize| {
        let window = &left[from..to];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    (1..4)
        .map(|beat| {
            let hit = beat * BEAT_FRAMES;
            let ducked = rms(hit + 1_200, hit + 6_000);
            let open = rms(hit + 18_000, hit + 23_000);
            assert!(open > 0.002, "beat {beat}: open rms {open}");
            ducked / open
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_sidechain_send_lets_the_kick_duck_the_pad_through_a_compressor() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, kick_track) = pad_and_kick(&sandbox, &mut client);
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": COMPRESSOR}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    for (param, value) in [
        (THRESHOLD, -40.0),
        (RATIO, 20.0),
        (ATTACK, 0.1),
        (RELEASE, 40.0),
    ] {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
    }
    let send = client.call(
        "set_mixer_send",
        json!({"track": kick_track, "to": pad_track, "level": 1.0, "sidechain": true}),
    );
    assert_eq!(
        send["state"]["sidechain_sends"],
        json!([pad_track]),
        "{send}"
    );

    // Internal detection: the steady pad compresses itself evenly, no dips.
    let even = duck_ratio(&render_left(&sandbox, &mut client, "internal.wav"));
    assert!(even > 0.9, "internal ratio {even}");

    let picked = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": SIDECHAIN, "value": 1.0}),
    );
    assert_eq!(picked["state"]["param"]["display"], "External", "{picked}");
    let ducked = duck_ratio(&render_left(&sandbox, &mut client, "keyed.wav"));
    assert!(ducked < 0.3, "keyed ratio {ducked}");

    // A level change keeps the send a sidechain send.
    let releveled = client.call(
        "set_mixer_send",
        json!({"track": kick_track, "to": pad_track, "level": 0.8}),
    );
    assert_eq!(releveled["state"]["sidechain_sends"], json!([pad_track]));
}

/// Id of the parameter called `name` on the effect in `slot`.
fn param_named(client: &mut Client, slot: u64, name: &str) -> u64 {
    let params = client.call(
        "get_processor_params",
        json!({"owner": {"owner": "effect", "slot": slot}}),
    );
    params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == name)
        .unwrap_or_else(|| panic!("no {name}: {params}"))["id"]
        .as_u64()
        .unwrap()
}

#[test]
fn the_ducker_pumps_on_the_song_beat_and_on_sidechain_hits() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, kick_track) = pad_and_kick(&sandbox, &mut client);
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": "openstudio.ducker"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    // The Gate shape holds the first 40% of each 1/4 cycle down.
    let shape = param_named(&mut client, slot, "Shape");
    let gated = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": shape, "value": 2.0}),
    );
    assert_eq!(gated["state"]["param"]["display"], "Gate", "{gated}");

    // Tempo trigger: the cycle follows the 120 BPM grid.
    let tempo = duck_ratio(&render_left(&sandbox, &mut client, "tempo.wav"));
    assert!(tempo < 0.3, "tempo ratio {tempo}");

    // Sidechain trigger with no key: nothing starts a cycle.
    let trigger = param_named(&mut client, slot, "Trigger");
    let picked = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": trigger, "value": 1.0}),
    );
    assert_eq!(picked["state"]["param"]["display"], "Sidechain", "{picked}");
    let idle = duck_ratio(&render_left(&sandbox, &mut client, "idle.wav"));
    assert!(idle > 0.9, "unkeyed ratio {idle}");

    // A sidechain send from the kick starts a cycle on every hit.
    client.call(
        "set_mixer_send",
        json!({"track": kick_track, "to": pad_track, "level": 1.0, "sidechain": true}),
    );
    let keyed = duck_ratio(&render_left(&sandbox, &mut client, "keyed.wav"));
    assert!(keyed < 0.3, "keyed ratio {keyed}");
}

#[test]
fn the_tremolo_chops_on_the_song_beat_and_the_rotary_spins_the_pad() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, _) = pad_and_kick(&sandbox, &mut client);
    let dry = render_left(&sandbox, &mut client, "dry.wav");
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": "openstudio.tremolo"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    // A hard square once a beat at full depth: open for the first half of
    // each beat, shut for the second.
    for (name, value, display) in [
        ("Sync", 8.0, "1/4"),
        ("Shape", 2.0, "Square"),
        ("Smooth", 0.0, "0%"),
        ("Depth", 1.0, "100%"),
    ] {
        let id = param_named(&mut client, slot, name);
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        assert_eq!(set["state"]["param"]["display"], display, "{set}");
    }
    let chopped = render_left(&sandbox, &mut client, "tremolo.wav");
    let rms = |samples: &[f32], from: usize, to: usize| {
        let window = &samples[from..to];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    for beat in 1..4 {
        let start = beat * BEAT_FRAMES;
        let open = rms(&chopped, start + 1_200, start + 10_800);
        let shut = rms(&chopped, start + 13_200, start + 22_800);
        assert!(open > 0.002, "beat {beat}: open {open}");
        assert!(shut < 0.02 * open, "beat {beat}: shut {shut} open {open}");
    }

    // Swap it for the rotary on fast: the pad keeps its level but moves.
    client.call("remove_effect", json!({"slot": slot}));
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": "openstudio.rotary"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let fast = param_named(&mut client, slot, "Fast");
    client.call(
        "set_processor_param",
        json!({"owner": {"owner": "effect", "slot": slot}, "param": fast, "value": 1.0}),
    );
    let spun = render_left(&sandbox, &mut client, "rotary.wav");
    let span = 4 * BEAT_FRAMES;
    let (level, wet) = (rms(&dry, 0, span), rms(&spun, 0, span));
    assert!(wet > 0.3 * level && wet < 2.0 * level, "{wet} vs {level}");
    let moved: f32 = dry[..span]
        .iter()
        .zip(&spun[..span])
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / span as f32;
    assert!(moved > 0.1 * level, "moved {moved}");
}

/// The Vocal Chain presets list in insert order and load onto a mixer
/// track's effect slots, and the vocal pack effects change the render.
#[test]
fn the_vocal_chain_builds_on_a_track_and_the_vocal_pack_renders() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, _) = pad_and_kick(&sandbox, &mut client);
    let dry = render_left(&sandbox, &mut client, "dry.wav");

    let listed = client.call("list_presets", json!({"text": "vocal chain"}));
    let presets = listed["presets"].as_array().unwrap().clone();
    let processors: Vec<&str> = presets
        .iter()
        .map(|preset| preset["processor"].as_str().unwrap())
        .collect();
    assert_eq!(
        processors,
        [
            "openstudio.pitch_corrector",
            "openstudio.deesser",
            COMPRESSOR,
            "openstudio.eq",
            "openstudio.doubler",
        ],
        "{listed}"
    );
    for preset in &presets {
        let slot = client.call(
            "add_effect",
            json!({"track": pad_track, "processor": preset["processor"]}),
        )["slot"]
            .as_u64()
            .unwrap();
        client.call(
            "load_preset",
            json!({"owner": {"owner": "effect", "slot": slot}, "preset": preset["id"]}),
        );
    }
    let chained = render_left(&sandbox, &mut client, "chained.wav");
    assert!(chained.iter().all(|sample| sample.is_finite()));

    // The rider rides the pad down to its lowest target, by name.
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": "openstudio.rider"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    for (name, value) in [("Target", -40.0), ("Range", 24.0), ("Speed", 1.0)] {
        let param = param_named(&mut client, slot, name);
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
    }
    let ridden = render_left(&sandbox, &mut client, "ridden.wav");
    let rms = |samples: &[f32]| {
        (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
    };
    assert!(
        rms(&ridden) < rms(&chained) * 0.5,
        "{} vs {}",
        rms(&ridden),
        rms(&chained)
    );
    assert!(rms(&dry) > 0.0);
}

#[test]
fn a_tideline_band_ducks_the_pad_from_a_sidechain_send() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, kick_track) = pad_and_kick(&sandbox, &mut client);
    let slot = client.call(
        "add_effect",
        json!({"track": pad_track, "processor": "openstudio.tideline"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let set = |client: &mut Client, name: &str, value: f64| {
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        )
    };
    client.call(
        "set_mixer_send",
        json!({"track": kick_track, "to": pad_track, "level": 1.0, "sidechain": true}),
    );
    // A low shelf over both the 55 Hz kick and the 220 Hz pad.
    for (name, value) in [
        ("Band 1 Frequency", 1_000.0),
        ("Band 1 Dynamics", 1.0),
        ("Band 1 Threshold", -50.0),
        ("Band 1 Ratio", 20.0),
        ("Band 1 Attack", 0.1),
        ("Band 1 Release", 40.0),
        ("Band 1 Range", -24.0),
    ] {
        set(&mut client, name, value);
    }
    let even = duck_ratio(&render_left(&sandbox, &mut client, "tide-internal.wav"));
    assert!(even > 0.9, "internal ratio {even}");
    let picked = set(&mut client, "Band 1 Key", 1.0);
    assert_eq!(picked["state"]["param"]["display"], "External", "{picked}");
    let ducked = duck_ratio(&render_left(&sandbox, &mut client, "tide-keyed.wav"));
    assert!(ducked < 0.3, "keyed ratio {ducked}");
}

#[test]
fn a_peak_controller_ducks_the_pad_volume_with_the_kick() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, kick_track) = pad_and_kick(&sandbox, &mut client);
    let created = client.call(
        "create_peak_controller",
        json!({"source": kick_track, "name": "Duck"}),
    );
    let controller = created["controller"].as_u64().unwrap();
    let target = json!({"target": "mixer_volume", "track": pad_track});
    let linked = client.call(
        "link_peak_controller",
        json!({"controller": controller, "target": target}),
    );
    assert_eq!(
        linked["state"]["controller"]["targets"][0]["target"], target,
        "{linked}"
    );
    for (setting, value) in [
        ("base", 0.5),
        ("volume", -0.5),
        ("tension", -0.8),
        ("attack_ms", 0.0),
        ("release_ms", 30.0),
    ] {
        client.call(
            "set_peak_controller",
            json!({"controller": controller,
                   "setting": {"setting": setting, "value": value}}),
        );
    }
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["controllers"][0]["volume"], -0.5, "{snapshot}");

    let ducked = duck_ratio(&render_left(&sandbox, &mut client, "peak.wav"));
    assert!(ducked < 0.6, "peak controller ratio {ducked}");

    client.call(
        "unlink_peak_controller",
        json!({"controller": controller, "target": target}),
    );
    let even = duck_ratio(&render_left(&sandbox, &mut client, "unlinked.wav"));
    assert!(even > 0.9, "unlinked ratio {even}");
    client.call("delete_peak_controller", json!({"controller": controller}));
    let snapshot = client.call("project_snapshot", json!({}));
    assert!(snapshot.get("controllers").is_none(), "{snapshot}");
}
/// RMS of the pad between beats, where no duck applies.
fn open_rms(left: &[f32]) -> f32 {
    let window = &left[BEAT_FRAMES + 18_000..BEAT_FRAMES + 23_000];
    (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
}

#[test]
fn internal_controllers_move_parameters_in_a_headless_render() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad_track, _) = pad_and_kick(&sandbox, &mut client);
    let snapshot = client.call("project_snapshot", json!({}));
    let kick_channel = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|channel| channel["name"] == "Kick 01")
        .map(|channel| channel["id"].as_u64().unwrap())
        .unwrap();
    let target = json!({"target": "mixer_volume", "track": pad_track});
    let open = open_rms(&render_left(&sandbox, &mut client, "plain.wav"));

    // An envelope restarted by each kick dips the pad and lets it rise.
    let created = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "envelope", "channel": kick_channel},
               "targets": [{"target": target}]}),
    );
    let envelope = created["controller"].as_u64().unwrap();
    assert_eq!(
        created["state"]["controller"]["kind"], "envelope",
        "{created}"
    );
    let set = client.call(
        "set_internal_controller",
        json!({"controller": envelope, "setting": {"setting": "points", "value": [
            {"time": 0, "value": 0.0}, {"time": 48, "value": 1.0}]}}),
    );
    assert_eq!(set["state"]["controller"]["points"][1]["time"], 48, "{set}");
    let ducked = duck_ratio(&render_left(&sandbox, &mut client, "envelope.wav"));
    assert!(ducked < 0.6, "envelope ratio {ducked}");
    client.call(
        "delete_internal_controller",
        json!({"controller": envelope}),
    );

    // An X-Y pad's Y output holds the pad at a fifth of the knob range.
    let xy = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "xy"}}),
    )["controller"]
        .as_u64()
        .unwrap();
    let linked = client.call(
        "link_internal_controller",
        json!({"controller": xy, "target": target, "output": 1, "min": 0.0, "max": 1.0}),
    );
    assert_eq!(
        linked["state"]["controller"]["targets"][0]["output"], 1,
        "{linked}"
    );
    client.call(
        "set_internal_controller",
        json!({"controller": xy, "setting": {"setting": "y", "value": 0.2}}),
    );
    let quiet = open_rms(&render_left(&sandbox, &mut client, "xy.wav"));
    assert!(quiet < open * 0.5, "xy {quiet} vs open {open}");
    let bad_output = client.try_call(
        "link_internal_controller",
        json!({"controller": xy, "target": {"target": "tempo"}, "output": 2}),
    );
    assert!(bad_output.unwrap_err().contains("output 2"));
    client.call(
        "unlink_internal_controller",
        json!({"controller": xy, "target": target}),
    );
    client.call("delete_internal_controller", json!({"controller": xy}));

    // Formula and keyboard settings round-trip; bad formulas say why.
    let formula = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "formula", "expression": "a * b"}}),
    )["controller"]
        .as_u64()
        .unwrap();
    let error = client
        .try_call(
            "set_internal_controller",
            json!({"controller": formula,
                   "setting": {"setting": "expression", "value": "sin(beat"}}),
        )
        .unwrap_err();
    assert!(error.contains("formula"), "{error}");
    let keyboard = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "keyboard", "channel": kick_channel}}),
    )["controller"]
        .as_u64()
        .unwrap();
    client.call(
        "set_internal_controller",
        json!({"controller": keyboard, "setting": {"setting": "key_low", "value": 36}}),
    );
    let peak = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "peak", "source": pad_track}}),
    )["controller"]
        .as_u64()
        .unwrap();
    let lfo = client.call(
        "set_internal_controller",
        json!({"controller": peak, "setting": {"setting": "lfo",
               "value": {"shape": "triangle", "sync_beats": 1.0, "amount": 0.5}}}),
    );
    assert_eq!(
        lfo["state"]["controller"]["lfo"]["sync_beats"], 1.0,
        "{lfo}"
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let controllers = snapshot["controllers"].as_array().unwrap();
    assert_eq!(controllers[0]["expression"], "a * b", "{snapshot}");
    assert_eq!(controllers[1]["key_low"], 36);
    assert_eq!(controllers[2]["kind"], "peak");
}

#[test]
fn audio_clip_gain_mute_stretch_mode_and_tempo_fit_headless() {
    let sandbox = Sandbox::new();
    // Four bars of 4/4 at 100 BPM: a click every 0.6 s for 9.6 s.
    let clicks = sandbox.write_clicks("Loop 100.wav", 9.6, 0.6);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let clip = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": clicks, "start": 0}),
    )["clip"]
        .as_u64()
        .unwrap();

    let fitted = client.call("fit_audio_clip_to_tempo", json!({"clip": clip}));
    assert_eq!(fitted["detected"], true, "{fitted}");
    let bpm = fitted["source_bpm"].as_f64().unwrap();
    assert!((bpm - 100.0).abs() < 0.05, "{fitted}");
    // Four bars of 384 ticks at the song tempo.
    let length = fitted["clip"]["length"].as_u64().unwrap();
    assert!(length.abs_diff(4 * 384) <= 2, "{fitted}");
    assert_eq!(fitted["clip"]["audio"]["stretch"]["mode"], "tempo");
    let given = client.call(
        "fit_audio_clip_to_tempo",
        json!({"clip": clip, "source_bpm": 120.0, "resize": false}),
    );
    assert_eq!(given["detected"], false, "{given}");
    assert_eq!(given["clip"]["audio"]["stretch"]["source_bpm"], 120.0);

    let tape = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "stretch": {"mode": "ratio", "ratio": 2.0},
               "stretch_mode": "resample"}),
    );
    assert_eq!(tape["clip"]["audio"]["stretch_mode"], "resample", "{tape}");
    let gained = client.call(
        "set_audio_clip_gain",
        json!({"clip": clip, "gain_db": -4.5}),
    );
    assert_eq!(gained["clip"]["audio"]["gain_db"], -4.5, "{gained}");
    assert_eq!(gained["clip"]["audio"]["stretch_mode"], "resample");
    let loud = client.try_call(
        "set_audio_clip_gain",
        json!({"clip": clip, "gain_db": 40.0}),
    );
    assert!(loud.unwrap_err().contains("clip gain"), "over +24 dB");

    let muted = client.call("set_clips_muted", json!({"clips": [clip], "muted": true}));
    assert_eq!(muted["state"]["clips"][0]["muted"], true, "{muted}");
    let snapshot = client.call("project_snapshot", json!({}));
    let saved = snapshot["clips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|summary| summary["id"] == clip)
        .unwrap();
    assert_eq!(saved["muted"], true, "{saved}");
    assert_eq!(saved["audio"]["gain_db"], -4.5);
}

#[test]
fn audio_clips_fade_crossfade_stretch_and_pitch_headless() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Pad.wav", 220.0, 1.0, 0.5);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let placed = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": tone, "start": 0}),
    );
    let clip = placed["clip"].as_u64().unwrap();
    // One second at 120 BPM is two beats.
    assert_eq!(placed["length"], 192, "{placed}");

    let faded = client.call(
        "set_audio_clip_fades",
        json!({"clip": clip, "fade_in": 24, "fade_out": 48, "fade_out_curve": "s_curve"}),
    );
    let audio = &faded["clip"]["audio"];
    assert_eq!(audio["fade_in"], 24, "{faded}");
    assert_eq!(audio["fade_out"], 48);
    assert_eq!(audio["fade_in_curve"], "linear");
    assert_eq!(audio["fade_out_curve"], "s_curve");
    assert_eq!(faded["state"]["audio"]["fade_in"], 24, "readback: {faded}");

    let stretched = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "stretch": {"mode": "ratio", "ratio": 2.0}, "semitones": 7, "cents": -20}),
    );
    assert_eq!(stretched["clip"]["length"], 384, "{stretched}");
    let audio = &stretched["clip"]["audio"];
    assert_eq!(audio["pitch_cents"], 680);
    assert_eq!(audio["stretch"]["mode"], "ratio");
    assert_eq!(audio["stretch"]["ratio"], 2.0);
    // Fades survive a stretch.
    assert_eq!(audio["fade_out"], 48);

    let fitted = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "stretch": {"mode": "tempo", "source_bpm": 60.0}, "resize": false}),
    );
    assert_eq!(
        fitted["clip"]["length"], 384,
        "resize false keeps the length"
    );
    assert_eq!(fitted["clip"]["audio"]["stretch"]["source_bpm"], 60.0);
    assert_eq!(fitted["clip"]["audio"]["pitch_cents"], 680, "pitch kept");
    // Semitones alone keep the -20 cents of 680 (7 semitones, -20 cents).
    let semitones = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "semitones": 5}),
    );
    assert_eq!(
        semitones["clip"]["audio"]["pitch_cents"], 480,
        "{semitones}"
    );
    client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "semitones": 7}),
    );
    // Varispeed: the shift also speeds the clip up. The tempo fit above
    // plays at half length; an octave of varispeed with no stretch halves
    // it the same way, so the clip keeps its 384 ticks.
    let tape = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "stretch": {"mode": "off"}, "semitones": 12, "cents": 0,
               "varispeed": true, "reverse": true}),
    );
    assert_eq!(tape["clip"]["length"], 384, "{tape}");
    assert_eq!(tape["clip"]["audio"]["varispeed"], true);
    assert_eq!(tape["clip"]["audio"]["reverse"], true);
    // Dropping varispeed at +12 plays at full length: twice as long.
    let slow = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "varispeed": false}),
    );
    assert_eq!(slow["clip"]["length"], 768, "{slow}");
    let back = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "stretch": {"mode": "tempo", "source_bpm": 60.0}, "semitones": 7,
               "cents": -20, "reverse": false}),
    );
    assert_eq!(back["clip"]["length"], 384, "{back}");

    // A second clip overlapping the first crossfades in the render.
    client.call(
        "place_audio_clip",
        json!({"track": track, "sample": tone, "start": 288}),
    );
    let wav = sandbox.path("clips.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");

    let too_long = client
        .try_call(
            "set_audio_clip_fades",
            json!({"clip": clip, "fade_in": 5000}),
        )
        .unwrap_err();
    assert!(too_long.contains("longer than the clip"), "{too_long}");
    let pitch = client
        .try_call(
            "set_audio_clip_stretch",
            json!({"clip": clip, "semitones": 13}),
        )
        .unwrap_err();
    assert!(pitch.contains("pitch shift of 1280 cents"), "{pitch}");
    let ratio = client
        .try_call(
            "set_audio_clip_stretch",
            json!({"clip": clip, "stretch": {"mode": "ratio", "ratio": 9.0}}),
        )
        .unwrap_err();
    assert!(ratio.contains("stretch ratio 9"), "{ratio}");
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let placed = client.call(
        "place_pattern_clips",
        json!({"clips": [{"pattern": pattern, "track": track, "start": 1536}]}),
    );
    let pattern_clip = placed["clips"][0].as_u64().unwrap();
    let not_audio = client
        .try_call(
            "set_audio_clip_fades",
            json!({"clip": pattern_clip, "fade_in": 1}),
        )
        .unwrap_err();
    assert!(not_audio.contains("is not an audio clip"), "{not_audio}");
}

#[test]
fn audio_clip_gain_and_tempo_follow_headless() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Loop.wav", 220.0, 2.0, 0.5);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let clip = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": tone, "start": 0}),
    )["clip"]
        .as_u64()
        .unwrap();

    let peak = |client: &mut Client, name: &str| {
        let rendered = client.call("render_wav", json!({"path": sandbox.path(name)}));
        rendered["measured"]["peak_dbfs"].as_f64().unwrap()
    };
    let plain = peak(&mut client, "plain.wav");
    let quiet = client.call(
        "set_audio_clip_gain",
        json!({"clip": clip, "gain_db": -12.0}),
    );
    assert_eq!(quiet["state"]["audio"]["gain_db"], -12.0, "{quiet}");
    let change = peak(&mut client, "quiet.wav") - plain;
    assert!((change + 12.0).abs() < 0.2, "{change} dB");
    let unknown = client
        .try_call(
            "set_audio_clip_stretch",
            json!({"clip": clip, "follow_tempo": true}),
        )
        .unwrap_err();
    assert!(unknown.contains("no source tempo"), "{unknown}");
    let declared = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "source_bpm": 60.0}),
    );
    assert_eq!(declared["clip"]["length"], 384, "{declared}");
    assert_eq!(declared["clip"]["audio"]["source_bpm"], 60.0);
    assert_eq!(declared["clip"]["audio"]["stretch"]["mode"], "off");
    let on = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "follow_tempo": true}),
    );
    assert_eq!(on["clip"]["length"], 192, "{on}");
    assert_eq!(on["clip"]["audio"]["stretch"]["mode"], "tempo");
    // A following clip keeps its length in beats when the tempo changes.
    client.call("set_tempo", json!({"bpm": 90.0}));
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["clips"][0]["length"], 192, "{snapshot}");
    client.call("set_tempo", json!({"bpm": 120.0}));
    let off = client.call(
        "set_audio_clip_stretch",
        json!({"clip": clip, "follow_tempo": false}),
    );
    assert_eq!(off["clip"]["length"], 384, "{off}");
    assert_eq!(off["clip"]["audio"]["source_bpm"], 60.0);
}

/// RMS of the left channel between two frames.
fn window_rms(left: &[f32], from: usize, to: usize) -> f32 {
    let window = &left[from..to];
    (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
}

/// An open hat held for the bar and a closed hat on beat 2, each on its own
/// channel in one pattern placed at the song start. Returns both channels.
fn hats(sandbox: &Sandbox, client: &mut Client) -> (u64, u64) {
    let open = sandbox.write_tone("Open Hat.wav", 3_000.0, 3.0, 0.0);
    let closed = sandbox.write_tone("Closed Hat.wav", 5_000.0, 0.02, 0.0);
    sandbox.write_library_config();
    client.call("set_tempo", json!({"bpm": 120.0}));
    let channel = |client: &mut Client, sample: &std::path::Path| {
        client.call("add_sampler_channel", json!({"sample": sample}))["channel"]
            .as_u64()
            .unwrap()
    };
    let (open_hat, closed_hat) = (channel(client, &open), channel(client, &closed));
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": open_hat,
               "notes": [{"start": 0, "length": BAR_TICKS, "key": 60}]}),
    );
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": closed_hat,
               "notes": [{"start": 96, "length": 24, "key": 60}]}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    (open_hat, closed_hat)
}

#[test]
fn a_cut_group_chokes_the_open_hat_in_a_headless_render() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (open_hat, closed_hat) = hats(&sandbox, &mut client);
    // From well after the closed hat ends to just before beat 3.
    let after = (BEAT_FRAMES + 4_800, 2 * BEAT_FRAMES - 1_000);

    let ringing = render_left(&sandbox, &mut client, "ringing.wav");
    let open_level = window_rms(&ringing, after.0, after.1);
    assert!(open_level > 0.1, "open hat rms {open_level}");

    for (channel, setting) in [(open_hat, "cut_by"), (closed_hat, "cut")] {
        let set = client.call(
            "set_channel",
            json!({"channel": channel, "setting": {"setting": setting, "value": 1}}),
        );
        assert_eq!(set["state"]["voice"][setting], 1, "{set}");
    }
    let choked = render_left(&sandbox, &mut client, "choked.wav");
    let before = window_rms(&choked, BEAT_FRAMES / 2, BEAT_FRAMES - 1_000);
    assert!(
        before > 0.1,
        "the open hat should ring until the cut: {before}"
    );
    let cut_level = window_rms(&choked, after.0, after.1);
    assert!(
        cut_level < 0.001,
        "choked rms {cut_level} vs open {open_level}"
    );
}

#[test]
fn cut_itself_shares_a_free_group_and_clears_it() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (open_hat, closed_hat) = hats(&sandbox, &mut client);
    client.call(
        "set_channel",
        json!({"channel": closed_hat, "setting": {"setting": "cut", "value": 1}}),
    );
    let on = client.call(
        "set_channel",
        json!({"channel": open_hat, "setting": {"setting": "cut_itself", "value": true}}),
    );
    let voice = &on["state"]["voice"];
    assert_eq!(voice["cut_itself"], true, "{on}");
    assert_eq!(voice["cut"], 2, "group 1 is taken by the closed hat");
    assert_eq!(voice["cut_by"], 2);
    let off = client.call(
        "set_channel",
        json!({"channel": open_hat, "setting": {"setting": "cut_itself", "value": false}}),
    );
    assert!(
        off["state"]["voice"].is_null(),
        "default voice rules are left out: {off}"
    );
}

#[test]
fn arp_mono_and_layer_tools_read_back_and_play() {
    let sandbox = Sandbox::new();
    let blip = sandbox.write_tone("Blip.wav", 440.0, 0.5, 40.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let lead = client.call("add_sampler_channel", json!({"sample": blip}))["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let chord: Vec<_> = [60, 64, 67]
        .iter()
        .map(|key| json!({"start": 0, "length": BAR_TICKS, "key": key}))
        .collect();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": lead, "notes": chord}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    // Beat 3 is silent while the blips of a held chord have died away.
    let beat3 = (2 * BEAT_FRAMES + 200, 2 * BEAT_FRAMES + 4_000);
    let plain = render_left(&sandbox, &mut client, "plain.wav");
    assert!(window_rms(&plain, beat3.0, beat3.1) < 0.001);

    let arp = client.call(
        "set_channel",
        json!({"channel": lead, "setting": {"setting": "arp",
               "value": {"direction": "up_down", "time_ticks": 96, "range": 2}}}),
    );
    let shown = &arp["state"]["voice"]["arp"];
    assert_eq!(shown["direction"], "up_down", "{arp}");
    assert_eq!(shown["range"], 2);
    assert_eq!(shown["time_ticks"], 96);
    assert_eq!(shown["gate"], 0.5, "untouched fields keep their default");
    let arpeggiated = render_left(&sandbox, &mut client, "arp.wav");
    let step = window_rms(&arpeggiated, beat3.0, beat3.1);
    assert!(
        step > 0.05,
        "an arpeggio step should sound on beat 3: {step}"
    );

    for (setting, value) in [
        ("mono", json!(true)),
        ("porta", json!(true)),
        ("slide_ms", json!(40.0)),
        ("swing_mix", json!(0.5)),
    ] {
        let set = client.call(
            "set_channel",
            json!({"channel": lead, "setting": {"setting": setting, "value": value}}),
        );
        assert_eq!(set["state"]["voice"][setting], value, "{set}");
    }
    let bad = client.try_call(
        "set_channel",
        json!({"channel": lead, "setting": {"setting": "cut", "value": 120}}),
    );
    let bad = bad.unwrap_err();
    assert!(bad.contains("invalid_argument"), "{bad}");

    let second = client.call("clone_channel", json!({"channel": lead}))["channel"]
        .as_u64()
        .unwrap();
    let layer = client.call(
        "add_layer_channel",
        json!({"name": "Stack", "children": [lead, second]}),
    );
    let layer_id = layer["channel"].as_u64().unwrap();
    assert_eq!(layer["state"]["source"]["type"], "layer", "{layer}");
    assert_eq!(layer["state"]["source"]["children"], json!([lead, second]));
    let reset = client.call(
        "set_channel",
        json!({"channel": layer_id, "setting": {"setting": "layer_children", "value": [second]}}),
    );
    assert_eq!(reset["state"]["source"]["children"], json!([second]));
    let nested = client.try_call("add_layer_channel", json!({"children": [layer_id]}));
    let nested = nested.unwrap_err();
    assert!(nested.contains("cannot be a layer child"), "{nested}");
}

#[test]
fn recording_settings_and_takes_work_headless() {
    let sandbox = Sandbox::new();
    let path = common::project_with_note_takes(&sandbox);
    let mut client = Client::spawn(&sandbox);
    client.call("open_project", json!({"path": path}));

    // Arm, input and monitoring are mixer track settings.
    for (setting, value) in [
        ("armed", json!(true)),
        ("input", json!(1)),
        ("monitor", json!("auto")),
    ] {
        client.call(
            "set_mixer_track",
            json!({"track": 2, "setting": {"setting": setting, "value": value}}),
        );
    }
    let track = client.call("get_mixer_track", json!({"track": 2}));
    assert_eq!(track["armed"], true, "{track}");
    assert_eq!(track["input"], 1, "{track}");
    assert_eq!(track["monitor"], "auto", "{track}");
    let master = client
        .try_call(
            "set_mixer_track",
            json!({"track": 0, "setting": {"setting": "armed", "value": true}}),
        )
        .unwrap_err();
    assert!(master.contains("master"), "{master}");
    let pair = client
        .try_call(
            "set_mixer_track",
            json!({"track": 2, "setting": {"setting": "input", "value": 16}}),
        )
        .unwrap_err();
    assert!(pair.contains("input pair 16"), "{pair}");
    client.call(
        "set_mixer_track",
        json!({"track": 2, "setting": {"setting": "input", "value": null}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 2}));
    assert!(track.get("input").is_none(), "{track}");

    // Takes: the snapshot lists them and select_take swaps the notes.
    let snapshot = client.call("project_snapshot", json!({}));
    let group = &snapshot["takes"][0];
    assert_eq!(group["kind"], "notes", "{snapshot}");
    assert_eq!(group["active"], 1);
    assert_eq!(group["note_counts"], json!([1, 2]));
    let id = group["id"].as_u64().unwrap();
    let pattern = group["pattern"].as_u64().unwrap();
    client.call("select_take", json!({"group": id, "take": 0}));
    let notes = client.call("get_pattern", json!({"pattern": pattern}));
    let text = notes.to_string();
    assert!(
        text.contains("\"key\":60") && !text.contains("\"key\":64"),
        "{notes}"
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["takes"][0]["active"], 0);
    let missing = client
        .try_call("select_take", json!({"group": id, "take": 5}))
        .unwrap_err();
    assert!(missing.contains("take 5"), "{missing}");
    client.call("undo", json!({}));
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["takes"][0]["active"], 1);

    // Punch, count-in and the latency offset belong to the running app.
    let live = client
        .try_call(
            "set_record_filter",
            json!({
                "punch": "range",
                "punch_start": 384,
                "punch_end": 768,
                "count_in_bars": 2,
                "latency_offset_us": 1250
            }),
        )
        .unwrap_err();
    assert!(live.starts_with("live_only"), "{live}");
}

#[test]
fn edit_pitch_detects_renders_and_writes_notes() {
    let sandbox = Sandbox::new();
    let voice = sandbox.write_tone("Voice.wav", 220.0, 1.0, 1.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let before = std::fs::read(&voice).unwrap();
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let placed = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": voice, "start": 0}),
    );
    let clip = &placed["clip"];

    let found = client.call("edit_pitch", json!({"op": "detect", "clip": clip}));
    let notes = found["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 1, "{found}");
    assert!((notes[0]["sung"].as_f64().unwrap() - 57.0).abs() < 0.05);
    assert!(found["path"].is_null(), "{found}");

    // Split in half, the first half up a fourth and the second tuned to C.
    let edits = json!([
        {"note": 0, "split_at": 0.5},
        {"note": 0, "semitones": 5},
        {"note": 1, "key": 60, "vibrato": 0, "formant": -1, "gain_db": -3},
    ]);
    let done = client.call(
        "edit_pitch",
        json!({"op": "render", "clip": clip, "edits": edits}),
    );
    let renders = sandbox.path("cache").join("Renders");
    let output = renders.join("Voice tuned.wav");
    assert_eq!(done["path"], json!(output), "{done}");
    assert_eq!(std::fs::read(&voice).unwrap(), before, "source untouched");
    let heard = client.call("edit_pitch", json!({"op": "detect", "clip": clip}));
    let sung: Vec<i64> = heard["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["pitch"].as_f64().unwrap().round() as i64)
        .collect();
    assert_eq!(sung, [62, 60], "{heard}");
    // The edits were saved with the clip, so they start from the recording.
    assert_eq!(heard["source"], json!(voice), "{heard}");
    let sung = heard["notes"][0]["sung"].as_f64().unwrap();
    assert!((sung - 57.0).abs() < 0.05, "{heard}");
    let again = client.call(
        "edit_pitch",
        json!({"op": "render", "clip": clip, "edits": [{"note": 1, "key": 59}]}),
    );
    assert_eq!(again["path"], json!(renders.join("Voice tuned 2.wav")));
    let pitch = |index: usize| again["notes"][index]["pitch"].as_f64().unwrap().round();
    assert_eq!((pitch(0), pitch(1)), (62.0, 59.0), "{again}");
    client.call("undo", json!({}));

    let made = client.call(
        "edit_pitch",
        json!({"op": "to_midi", "source": voice, "edits": edits, "name": "Double"}),
    );
    assert_eq!(made["midi_notes"], 2, "{made}");
    let detail = client.call("get_pattern", json!({"pattern": made["pattern"]}));
    let notes = &detail["lanes"][0];
    let keys: Vec<&Value> = notes["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| &note["key"])
        .collect();
    assert_eq!(keys, [62, 60], "{notes}");

    client.call("undo", json!({}));
    client.call("undo", json!({}));
    let back = client.call("edit_pitch", json!({"op": "detect", "clip": clip}));
    assert_eq!(back["source"], json!(voice), "{back}");

    let outside = sandbox.path("outside.wav");
    std::fs::copy(&voice, &outside).unwrap();
    let refused = client.try_call("edit_pitch", json!({"op": "detect", "source": outside}));
    assert!(refused.is_err(), "outside the library");
    let bad = client.try_call(
        "edit_pitch",
        json!({"op": "render", "clip": clip, "edits": [{"note": 7, "semitones": 1}]}),
    );
    assert!(bad.unwrap_err().contains("edits[0]: note 7"));
}

#[test]
fn edit_audio_file_writes_a_new_wav_and_places_it() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Tone.wav", 220.0, 0.5, 4.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let before = std::fs::read(&tone).unwrap();

    let output = sandbox.path("edited.wav");
    let edited = client.call(
        "edit_audio_file",
        json!({
            "source": tone,
            "output": output,
            "ops": [
                {"op": "trim", "range": {"start": 0, "end": 12000}},
                {"op": "copy", "range": {"start": 0, "end": 2000}},
                {"op": "paste", "at": 12000},
                {"op": "reverse"},
                {"op": "fade_out", "range": {"start": 13000, "end": 14000}},
                {"op": "insert_silence", "at": 0, "frames": 1000},
                {"op": "normalize", "peak_db": -6.0}
            ]
        }),
    );
    assert_eq!(edited["frames"], 15000, "{edited}");
    assert_eq!(edited["sample_rate"], 48000);
    assert_eq!(edited["channels"], 1);
    let peak = edited["peak"].as_f64().unwrap();
    assert!((peak - 0.501).abs() < 0.01, "{edited}");
    assert!(edited["clip"].is_null());
    assert!(output.is_file());
    assert_eq!(std::fs::read(&tone).unwrap(), before, "source untouched");

    // The source is never replaced without overwrite.
    let refused = client.try_call(
        "edit_audio_file",
        json!({"source": tone, "output": tone, "ops": [{"op": "silence"}]}),
    );
    assert!(refused.unwrap_err().contains("overwrite"));
    assert_eq!(std::fs::read(&tone).unwrap(), before);

    // A bad op writes nothing.
    let none = sandbox.path("none.wav");
    let bad = client.try_call(
        "edit_audio_file",
        json!({"source": tone, "output": none, "ops": [{"op": "paste", "at": 0}]}),
    );
    assert!(bad.unwrap_err().contains("nothing to paste"));
    assert!(!none.exists());

    // Send to playlist: the new file becomes an audio clip, one undo step.
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let placed_path = sandbox.path("placed.wav");
    let placed = client.call(
        "edit_audio_file",
        json!({
            "source": tone,
            "output": placed_path,
            "ops": [{"op": "gain", "db": -3.0}],
            "place": {"track": track, "start": 384}
        }),
    );
    let clip = placed["clip"]
        .as_u64()
        .unwrap_or_else(|| panic!("{placed}"));
    let snapshot = client.call("project_snapshot", json!({}));
    let found = snapshot["clips"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == clip)
        .unwrap_or_else(|| panic!("{snapshot}"))
        .clone();
    assert_eq!(found["start"], 384);
    client.call("undo", json!({}));
    let undone = client.call("project_snapshot", json!({}));
    assert!(
        !undone["clips"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["id"] == clip)
    );
}

#[test]
fn edit_audio_file_cleans_loops_and_repoints_clips_and_samplers() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Tone.wav", 220.0, 0.5, 4.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let place = |client: &mut Client, start: u64| {
        client.call(
            "place_audio_clip",
            json!({"track": track, "sample": tone, "start": start}),
        )["clip"]
            .clone()
    };
    let (first, second) = (place(&mut client, 0), place(&mut client, 768));
    let sampler = client.call("add_sampler_channel", json!({"sample": tone}))["channel"].clone();

    // The default folder is beside the project, so it must be saved.
    let trim = json!([{"op": "trim", "range": {"start": 0, "end": 6000}}]);
    let unsaved = client.try_call(
        "edit_audio_file",
        json!({"ops": trim, "replace": {"clip": first}}),
    );
    assert!(unsaved.is_err(), "{unsaved:?}");
    let project = sandbox.path("song.osp");
    client.call("save_project", json!({"path": project}));

    // No source: the clip's own file is read. Only that clip changes, and it
    // is cut to the shorter audio.
    let edited = client.call(
        "edit_audio_file",
        json!({"ops": trim, "replace": {"clip": first}}),
    );
    let samples = sandbox.path("Samples");
    assert_eq!(
        edited["path"],
        json!(samples.join("Tone edit.wav")),
        "{edited}"
    );
    assert_eq!(edited["frames"], 6000);
    let snapshot = client.call("project_snapshot", json!({}));
    let clip = |snapshot: &Value, id: &Value| {
        snapshot["clips"]
            .as_array()
            .unwrap()
            .iter()
            .find(|clip| clip["id"] == *id)
            .unwrap_or_else(|| panic!("{snapshot}"))
            .clone()
    };
    let (changed, kept) = (clip(&snapshot, &first), clip(&snapshot, &second));
    assert!(
        changed["length"].as_u64() < kept["length"].as_u64(),
        "{changed} {kept}"
    );
    assert_ne!(changed["source"]["channel"], kept["source"]["channel"]);
    client.call("undo", json!({}));
    let undone = clip(&client.call("project_snapshot", json!({})), &first);
    assert_eq!(undone["source"]["channel"], kept["source"]["channel"]);

    // Every new op, on the sampler, with a second numbered file.
    let edited = client.call(
        "edit_audio_file",
        json!({
            "snap": true,
            "replace": {"channel": sampler},
            "ops": [
                {"op": "remove_dc"},
                {"op": "learn_noise", "range": {"start": 0, "end": 4000}},
                {"op": "reduce_noise", "amount": 0.0},
                {"op": "crossfade_loop", "fade": 1000},
                {"op": "fade_in", "range": {"start": 0, "end": 500}, "curve": "s_curve"},
                {"op": "normalize", "lufs": -18.0}
            ]
        }),
    );
    assert_eq!(
        edited["path"],
        json!(samples.join("Tone edit 2.wav")),
        "{edited}"
    );
    assert_eq!(edited["frames"], 23000);
    let snapshot = client.call("project_snapshot", json!({}));
    let channel = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|channel| channel["id"] == sampler)
        .unwrap()
        .to_string();
    assert!(channel.contains("Tone edit 2.wav"), "{channel}");

    for (arguments, message) in [
        (json!({"ops": []}), "give source"),
        (
            json!({"ops": [{"op": "normalize", "lufs": -14.0, "peak_db": 0.0}],
                   "replace": {"channel": sampler}}),
            "not both",
        ),
        (
            json!({"ops": [{"op": "reduce_noise"}], "replace": {"channel": sampler}}),
            "learn the noise",
        ),
        (
            json!({"ops": [], "replace": {"channel": sampler},
                   "place": {"track": track, "start": 0}}),
            "not both",
        ),
        (json!({"ops": [], "replace": {"clip": 999_999}}), "999999"),
    ] {
        let refused = client.try_call("edit_audio_file", arguments).unwrap_err();
        assert!(refused.contains(message), "{refused}");
    }
    assert!(!samples.join("Tone edit 3.wav").exists());

    // The same swap without an edit, as a batch command.
    client.call(
        "apply_batch",
        json!({"commands": [
            {"op": "replace_sample", "target": {"channel": sampler}, "sample": tone}
        ]}),
    );
    let snapshot = client.call("project_snapshot", json!({})).to_string();
    assert!(!snapshot.contains("Tone edit 2.wav"), "{snapshot}");
}

#[test]
fn visualizer_effects_are_added_tuned_and_pass_audio_through() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Tone.wav", 330.0, 1.0, 1.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let processors = client.call("list_processors", json!({"kind": "effect"}));
    let text = processors.to_string();
    assert!(text.contains("openstudio.visualizer"), "{text}");
    assert!(text.contains("openstudio.spectrum"), "{text}");

    let channel = client.call("add_sampler_channel", json!({"sample": tone}))["channel"]
        .as_u64()
        .unwrap();
    let mixer = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
        .as_u64()
        .unwrap();
    let mut slots = Vec::new();
    for (processor, param, value, shown) in [
        ("openstudio.visualizer", 0, 80.0, "80"),
        ("openstudio.spectrum", 3, 4.5, "4.5"),
    ] {
        let slot = client.call(
            "add_effect",
            json!({"track": mixer, "processor": processor}),
        )["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let set = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == param)
            .unwrap_or_else(|| panic!("{params}"))
            .clone();
        assert!(set["display"].as_str().unwrap().contains(shown), "{set}");
        slots.push(slot);
    }

    // Both are transparent: the render matches one without them.
    let pattern = client.call("create_pattern", json!({"name": "Hit"}))["pattern"].clone();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"key": 60, "start": 0, "length": 96}]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"pattern": pattern, "track": track, "start": 0}]}),
    );
    let with = client.call("render_wav", json!({"path": sandbox.path("with.wav")}));
    for slot in &slots {
        client.call("remove_effect", json!({"slot": slot}));
    }
    let without = client.call("render_wav", json!({"path": sandbox.path("without.wav")}));
    assert!(with["peak"].as_f64().unwrap() > 0.0, "{with}");
    assert_eq!(with["peak"], without["peak"], "{with} vs {without}");
    assert_eq!(
        std::fs::read(sandbox.path("with.wav")).unwrap(),
        std::fs::read(sandbox.path("without.wav")).unwrap()
    );

    for (tool, args) in [
        ("read_visualizer", json!({"slot": slots[0]})),
        ("read_effect_meters", json!({"slot": slots[0]})),
        ("open_audio_editor", json!({"path": tone})),
        ("open_pitch_editor", json!({"path": tone})),
        ("show_panel", json!({"panel": "audio_editor"})),
    ] {
        let live = client.try_call(tool, args);
        assert!(live.unwrap_err().contains("live_only"), "{tool}");
    }
}

#[test]
fn load_preset_changes_how_a_channel_renders() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let listed = client.call(
        "list_presets",
        json!({"role": "sub_bass", "genre": "trap", "processor": "openstudio.synth"}),
    );
    let first = &listed["presets"][0];
    assert_eq!(first["role"], "sub_bass", "{listed}");
    assert_eq!(first["processor"], "openstudio.synth", "{listed}");
    assert!(
        listed["fx_chain"]
            .as_array()
            .is_some_and(|chain| !chain.is_empty()),
        "{listed}"
    );
    let bad = client
        .try_call("list_presets", json!({"role": "tuba"}))
        .unwrap_err();
    assert!(bad.contains("valid roles: kick"), "{bad}");

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth", "name": "Sub"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pattern =
        client.call("create_pattern", json!({"name": "Sub", "length_steps": 16}))["pattern"]
            .as_u64()
            .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 36},
            {"start": 192, "length": 192, "key": 43}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let plain = render_left(&sandbox, &mut client, "default.wav");

    let owner = json!({"owner": "channel", "channel": channel});
    let id = first["id"].as_str().unwrap();
    let loaded = client.call(
        "load_preset",
        json!({"owner": owner, "preset": {"kind": "factory", "id": id}}),
    );
    assert!(loaded["state"]["params"].is_array(), "{loaded}");
    let preset = render_left(&sandbox, &mut client, "preset.wav");
    let difference: f32 = plain
        .iter()
        .zip(&preset)
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / plain.len() as f32;
    assert!(
        difference > 1e-3,
        "preset render matches default: {difference}"
    );

    let wrong = client
        .try_call(
            "load_preset",
            json!({"owner": owner, "preset": {"kind": "factory",
                   "id": "Instruments/Bass Drum/House Punch"}}),
        )
        .unwrap_err();
    assert!(wrong.starts_with("invalid_argument"), "{wrong}");
    assert!(wrong.contains("Instruments/Synth/"), "{wrong}");

    // One call makes a channel that already has the sound.
    let kick = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.kick", "preset": "Instruments/Bass Drum/House Punch"}),
    );
    let kick_owner = json!({"owner": "channel", "channel": kick["channel"]});
    let params = client.call("get_processor_params", json!({"owner": kick_owner}));
    let decay = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Decay")
        .unwrap()
        .clone();
    assert_eq!(decay["value"], 420.0, "{params}");
}

/// The underground bank: jerk bells and leads are listed first for their
/// genre, and an Atlas rompler preset brings its layer patches with it.
#[test]
fn underground_presets_list_by_genre_and_load_atlas_layers() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    for role in ["bell", "lead"] {
        let listed = client.call("list_presets", json!({"role": role, "genre": "jerk"}));
        let presets = listed["presets"].as_array().unwrap();
        let jerk = presets
            .iter()
            .take(3)
            .filter(|preset| {
                preset["genres"]
                    .as_array()
                    .is_some_and(|genres| genres.contains(&json!("jerk")))
            })
            .count();
        assert_eq!(jerk, 3, "{role}: {listed}");
    }
    let listed = client.call(
        "list_presets",
        json!({"role": "bell", "genre": "jerk", "processor": "openstudio.atlas"}),
    );
    let id = listed["presets"][0]["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("Instruments/Atlas/"), "{listed}");

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.atlas", "preset": "Instruments/Atlas/Cathedral Ahh"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let layers = |client: &mut Client| {
        let snapshot = client.call("project_snapshot", json!({}));
        snapshot["channels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == channel)
            .unwrap()["source"]["layers"]
            .clone()
    };
    assert_eq!(
        layers(&mut client),
        json!(["Air Choir", "Soft Pad", null, null])
    );
    let owner = json!({"owner": "channel", "channel": channel});
    client.call("load_preset", json!({"owner": owner, "preset": id}));
    assert_ne!(layers(&mut client)[0], json!("Air Choir"));

    // Shift step gates for chopped leads load onto an effect slot.
    let gates = client.call("list_presets", json!({"processor": "openstudio.shift"}));
    assert!(gates["total"].as_u64().unwrap() >= 4, "{gates}");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.shift"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let loaded = client.call(
        "load_preset",
        json!({"owner": {"owner": "effect", "slot": slot},
               "preset": "Effects/Shift/Jerk Lead Chop"}),
    );
    let gate = loaded["state"]["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Gate")
        .unwrap()
        .clone();
    assert_eq!(gate["value"], 1.0, "{loaded}");
}

/// The Prism jerk, plugg and pluggnb presets: every one is listed for its
/// genres, leads the Prism list for each melodic role, and loads onto a
/// Prism channel.
#[test]
fn prism_jerk_presets_list_by_genre_and_load() {
    const IDS: [&str; 15] = [
        "Instruments/Prism/Halo Sine Lead",
        "Instruments/Prism/Cartridge Square Lead",
        "Instruments/Prism/Hollow Reed Flute",
        "Instruments/Prism/Kettle Whistle",
        "Instruments/Prism/Chant Vowel Lead",
        "Instruments/Prism/Tin Music Box",
        "Instruments/Prism/Snow Globe Bell",
        "Instruments/Prism/Sugar Glass Pluck",
        "Instruments/Prism/Pixel Stair Arp",
        "Instruments/Prism/Bitcrumb Arp",
        "Instruments/Prism/Nimbus Detune Pad",
        "Instruments/Prism/Lavender Air Pad",
        "Instruments/Prism/Velvet Dream Keys",
        "Instruments/Prism/Satin Tine Keys",
        "Instruments/Prism/Wobble Tape Keys",
    ];
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let ids = |listed: &serde_json::Value| -> Vec<String> {
        listed["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|preset| preset["id"].as_str().unwrap().to_owned())
            .collect()
    };
    for genre in ["jerk", "plugg", "pluggnb"] {
        let listed = client.call(
            "list_presets",
            json!({"genre": genre, "processor": "openstudio.prism", "limit": 200}),
        );
        let found = ids(&listed);
        for id in IDS {
            assert!(found.iter().any(|item| item == id), "{genre}: {id}");
        }
    }
    for (role, genre) in [
        ("lead", "jerk"),
        ("bell", "jerk"),
        ("pluck", "jerk"),
        ("arp", "jerk"),
        ("pad", "pluggnb"),
        ("keys", "pluggnb"),
    ] {
        let listed = client.call(
            "list_presets",
            json!({"role": role, "genre": genre, "processor": "openstudio.prism"}),
        );
        let first = &listed["presets"][0];
        assert!(
            first["genres"]
                .as_array()
                .is_some_and(|genres| genres.contains(&json!(genre))),
            "{role} {genre}: {listed}"
        );
        assert_eq!(first["role"], role, "{listed}");
    }

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism", "preset": "Instruments/Prism/Halo Sine Lead"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let loaded = client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Prism/Tin Music Box"}),
    );
    let param = |name: &str| {
        loaded["state"]["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap()["value"]
            .clone()
    };
    assert_eq!(param("A Octave"), 1.0, "{loaded}");
    assert_eq!(param("Amp Sustain"), 0.0, "{loaded}");
    assert_eq!(param("B Table"), 8.0, "{loaded}");
}

/// The supersaw and pitch envelope parameters of Stack, Prism and Tri Osc
/// set by name over MCP, read back and render; the new factory presets are
/// listed for trap leads and plucks.
#[test]
fn synth_depth_params_set_read_back_and_render() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let settings: [(&str, &[(&str, f64)]); 3] = [
        (
            "openstudio.stack",
            &[
                ("Unison Voices", 8.0),
                ("Unison Mix", 0.7),
                ("Unison Drift", 0.5),
                ("Random Phase", 1.0),
                ("Hyper Curve", 1.0),
            ],
        ),
        (
            "openstudio.prism",
            &[
                ("A Unison", 9.0),
                ("A Detune Curve", 2.0),
                ("Pitch Env Amount", 24.0),
                ("Pitch Env Decay", 45.0),
            ],
        ),
        (
            "openstudio.triosc",
            &[
                ("Pitch Env Amount", 36.0),
                ("Pitch Env Decay", 30.0),
                ("Pitch Env Curve", 0.7),
            ],
        ),
    ];
    let pattern = client.call("create_pattern", json!({"length_steps": 16}))["pattern"]
        .as_u64()
        .unwrap();
    for (index, (processor, values)) in settings.iter().enumerate() {
        let channel =
            client.call("add_instrument_channel", json!({"processor": processor}))["channel"]
                .as_u64()
                .unwrap();
        let owner = json!({"owner": "channel", "channel": channel});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let id = |name: &str| {
            params["params"]
                .as_array()
                .unwrap()
                .iter()
                .find(|param| param["name"] == name)
                .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
                .as_u64()
                .unwrap()
        };
        for (name, value) in *values {
            client.call(
                "set_processor_param",
                json!({"owner": owner, "param": id(name), "value": value}),
            );
        }
        let read = client.call("get_processor_params", json!({"owner": owner}));
        for (name, value) in *values {
            let param = read["params"]
                .as_array()
                .unwrap()
                .iter()
                .find(|param| param["name"] == *name)
                .unwrap();
            assert_eq!(param["value"], *value, "{processor} {name}: {read}");
        }
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": 0, "length": BAR_TICKS / 2, "key": 60 + index * 4}]}),
        );
    }
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let wav = sandbox.path("depth.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    assert!(rendered["peak"].as_f64().unwrap() > 0.01, "{rendered}");

    for (role, preset) in [
        ("lead", "Instruments/Stack/Rage Supersaw"),
        ("pluck", "Instruments/Tri Osc/Zap Pluck"),
        ("pluck", "Instruments/Prism/Zap Supersaw"),
    ] {
        let listed = client.call("list_presets", json!({"role": role, "genre": "trap"}));
        assert!(
            listed["presets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == preset),
            "{preset} not listed: {listed}"
        );
    }
}

#[test]
fn sample_classes_follow_names_and_one_shots_get_a_root() {
    let sandbox = Sandbox::new();
    let kit = sandbox.write_class_kit();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    assert_eq!(
        client.call("connection_status", json!({}))["mode"],
        "headless"
    );
    common::check_class_kit(&mut client, &kit);
}

#[test]
fn thump_starts_from_a_preset_takes_params_and_renders_a_glide() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let listed = client.call(
        "list_presets",
        json!({"role": "bass", "processor": "openstudio.thump"}),
    );
    assert_eq!(
        listed["presets"][0]["processor"], "openstudio.thump",
        "{listed}"
    );
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.thump", "preset": "Instruments/Thump/Plugg Late Thump"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let by_name = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {params}"))
            .clone()
    };
    assert_eq!(by_name("Kick Offset")["value"], 12.0, "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": by_name("Glide")["id"], "value": 150.0}),
    );
    assert_eq!(set["state"]["param"]["value"], 150.0, "{set}");

    let pattern =
        client.call("create_pattern", json!({"name": "808", "length_steps": 16}))["pattern"]
            .as_u64()
            .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 384, "key": 36},
            {"start": 192, "length": 192, "key": 43}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let left = render_left(&sandbox, &mut client, "thump.wav");
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| sample.abs() > 0.05));

    // A portamento note glides even with no overlap: it renders differently
    // from the same note played plain.
    let mut second = |glide: &str, name: &str| {
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel, "mode": "replace_lane", "notes": [
                {"start": 0, "length": 96, "key": 36},
                {"start": 192, "length": 192, "key": 48, "glide": glide}
            ]}),
        );
        render_left(&sandbox, &mut client, name)
    };
    let plain = second("off", "plain.wav");
    let glided = second("portamento", "porta.wav");
    // Tick 192 is two beats in; the glide lasts the channel's 100 ms slide
    // time.
    let bpm = client.call("project_info", json!({}))["tempo_bpm"]
        .as_f64()
        .unwrap();
    let rate = hound::WavReader::open(sandbox.path("plain.wav"))
        .unwrap()
        .spec()
        .sample_rate;
    let start = (2.0 * 60.0 / bpm * f64::from(rate)) as usize;
    let window = |audio: &[f32]| audio[start..start + rate as usize / 10].to_vec();
    let differs = window(&plain)
        .iter()
        .zip(window(&glided))
        .any(|(a, b)| (a - b).abs() > 0.05);
    assert!(differs, "the portamento note sounds like a plain one");
}

#[test]
fn pattern_stats_and_render_report_tell_sections_apart() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let (pad, lead) = common::verse_and_drop(&sandbox, &mut client);
    common::check_verse_and_drop(&mut client, pad, lead);
    common::check_render_loudness_matches_report(&sandbox, &mut client);
}

/// The Prism bass, pad and FX bank lists for trap and drill roles, loads
/// onto a channel and renders a bass line.
#[test]
fn prism_bass_bank_lists_by_role_loads_and_renders() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    for (role, genre, preset) in [
        ("bass", "drill", "Instruments/Prism/Midnight Reese"),
        ("sub_bass", "trap", "Instruments/Prism/Pressure Sub"),
        ("pad", "drill", "Instruments/Prism/Cold Cathedral Drone"),
        ("fx", "rage", "Instruments/Prism/Shard Glitch"),
    ] {
        let listed = client.call(
            "list_presets",
            json!({"role": role, "genre": genre, "processor": "openstudio.prism"}),
        );
        assert!(
            listed["presets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == preset),
            "{preset} not listed: {listed}"
        );
    }

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism", "preset": "Instruments/Prism/Midnight Reese"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pattern = client.call(
        "create_pattern",
        json!({"name": "Reese", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 96, "key": 36},
            {"start": 96, "length": 96, "key": 43},
            {"start": 192, "length": 192, "key": 34}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let rendered = client.call("render_wav", json!({"path": sandbox.path("reese.wav")}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let peak = rendered["peak"].as_f64().unwrap();
    assert!((0.01..1.0).contains(&peak), "{rendered}");

    let owner = json!({"owner": "channel", "channel": channel});
    let loaded = client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Prism/Skyline Riser"}),
    );
    let attack = loaded["state"]["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Amp Attack")
        .unwrap()
        .clone();
    assert_eq!(attack["value"], 3_000.0, "{loaded}");
}

#[test]
fn a_launch_grid_is_filled_saved_and_undone() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Loop.wav", 220.0, 1.0, 1.0);
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 440.0, 0.2, 5.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("new_project", json!({"name": "Jam"}));
    let track = client.call("add_playlist_track", json!({"index": 0}))["track"].clone();
    let pattern = client.call("create_pattern", json!({"name": "Hats"}))["pattern"].clone();

    let set = client.call(
        "set_performance_mode",
        json!({"enabled": true, "quantize": "two_bars"}),
    );
    assert_eq!(set["state"]["performance"]["quantize"], "two_bars", "{set}");
    client.call(
        "set_launch_slot",
        json!({"track": track, "scene": 0, "key": 36,
               "content": {"type": "pattern", "pattern": pattern}}),
    );
    client.call(
        "set_launch_slot",
        json!({"track": track, "scene": 1, "mode": "gate",
               "content": {"type": "audio", "sample": tone, "length": 384}}),
    );
    let filled = client.call(
        "set_launch_slot",
        json!({"track": track, "scene": 2, "content": {"type": "stop"}}),
    );
    let slots = &filled["state"]["performance"]["slots"];
    assert_eq!(slots.as_array().unwrap().len(), 3, "{filled}");
    assert_eq!(slots[0]["key"], 36);
    assert_eq!(slots[0]["mode"], "trigger");
    assert_eq!(slots[1]["content"]["length"], 384);
    assert_eq!(slots[2]["content"]["type"], "stop");

    for (args, expected) in [
        (
            json!({"track": track, "scene": 8, "content": {"type": "stop"}}),
            "scenes are 0 to 7",
        ),
        (
            json!({"track": track, "scene": 3, "content": {"type": "pattern", "pattern": 9999}}),
            "pattern 9999 not found",
        ),
        (
            json!({"track": track, "scene": 3, "content": {"type": "audio", "sample": outside}}),
            "library",
        ),
    ] {
        let error = client.try_call("set_launch_slot", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }

    let path = sandbox.path("jam.osp");
    client.call("save_project", json!({"path": path}));
    client.call("undo", json!({}));
    let undone = client.call("project_snapshot", json!({}));
    assert_eq!(undone["performance"]["slots"].as_array().unwrap().len(), 2);
    client.call("redo", json!({}));
    client.call("save_project", json!({"path": path}));
    client.call("open_project", json!({"path": path}));
    let reopened = client.call("project_snapshot", json!({}));
    assert_eq!(reopened["performance"]["enabled"], true);
    assert_eq!(&reopened["performance"]["slots"], slots);
}

/// A tick far past any song used to be accepted, then a render ran for
/// ever or a tempo map tried to allocate petabytes and killed the server.
#[test]
fn song_positions_past_the_limit_are_refused() {
    const FAR: u64 = 1_000_000_000_000_000;
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let snapshot = client.call("project_snapshot", json!({}));
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let channel = snapshot["channels"][0]["id"].as_u64().unwrap();
    let pattern = client.call("create_pattern", json!({"length_steps": 16}))["pattern"]
        .as_u64()
        .unwrap();
    let clip = client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    )["clips"][0]
        .as_u64()
        .unwrap();
    let far_points = json!([{"time": 0, "value": 0.5}, {"time": FAR, "value": 0.6}]);
    let refused = [
        (
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": FAR, "length": 24, "key": 60}]}),
        ),
        (
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": u64::MAX, "length": u64::MAX, "key": 60}]}),
        ),
        ("create_pattern", json!({"length_steps": u32::MAX})),
        (
            "place_pattern_clips",
            json!({"clips": [{"track": track, "pattern": pattern, "start": FAR}]}),
        ),
        (
            "move_clips",
            json!({"moves": [{"clip": clip, "start": FAR}]}),
        ),
        (
            "resize_clips",
            json!({"resizes": [{"clip": clip, "length": FAR}]}),
        ),
        (
            "create_automation",
            json!({"target": {"target": "tempo"}, "points": far_points,
                   "place": {"track": track, "start": 0}}),
        ),
        (
            "create_automation",
            json!({"target": {"target": "tempo"},
                   "points": [{"time": 0, "value": 0.5}, {"time": 384, "value": 0.6}],
                   "place": {"track": track, "start": FAR}}),
        ),
        ("set_loop_region", json!({"start": 0, "end": FAR})),
        (
            "render_wav",
            json!({"path": sandbox.path("far.wav"), "range": {"ticks": {"start": 0, "end": FAR}}}),
        ),
    ];
    for (tool, args) in refused {
        let error = client.try_call(tool, args).unwrap_err();
        assert!(error.contains("past the song limit"), "{tool}: {error}");
    }
    // Nothing was added, so the server still renders the one-bar song.
    let info = client.call("project_info", json!({}));
    assert_eq!(info["song_length"], 384, "{info}");
    client.call("pattern_stats", json!({}));
}

/// Routing errors name tracks by number, and master, which only feeds the
/// output, takes no route or send instead of storing one it ignores.
#[test]
fn mixer_routing_errors_are_plain_and_master_has_no_route() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let route = |to: u64| json!({"setting": "route_to", "value": to});
    let master = client
        .try_call("set_mixer_track", json!({"track": 0, "setting": route(1)}))
        .unwrap_err();
    assert!(master.contains("master (track 0) has no route"), "{master}");
    let state = client.call("get_mixer_track", json!({"track": 0}));
    assert_eq!(state["route_to"], 0, "{state}");
    let send = client
        .try_call("set_mixer_send", json!({"track": 0, "to": 1, "level": 1.0}))
        .unwrap_err();
    assert!(
        send.contains("master (track 0) has no route or sends"),
        "{send}"
    );
    let own = client
        .try_call("set_mixer_send", json!({"track": 1, "to": 1, "level": 1.0}))
        .unwrap_err();
    assert!(own.contains("mixer track 1 cannot send to itself"), "{own}");
    client.call("set_mixer_send", json!({"track": 1, "to": 2, "level": 1.0}));
    let looped = client
        .try_call("set_mixer_send", json!({"track": 2, "to": 1, "level": 1.0}))
        .unwrap_err();
    assert!(looped.contains("would loop through track 1"), "{looped}");
    for error in [master, send, own, looped] {
        assert!(!error.contains("MixerTrackIndex"), "{error}");
    }
}

/// A huge sample rate used to render, and at u32::MAX a long song would
/// need tens of gigabytes of buffer.
#[test]
fn render_sample_rates_stay_in_range() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    for rate in [0, 7_999, 384_001, u64::from(u32::MAX)] {
        let error = client
            .try_call(
                "render_wav",
                json!({"path": sandbox.path("rate.wav"), "sample_rate": rate}),
            )
            .unwrap_err();
        assert!(
            error.contains(&format!("sample rate {rate} is outside 8000..=384000")),
            "{error}"
        );
    }
    let rendered = client.call(
        "render_wav",
        json!({"path": sandbox.path("rate.wav"), "sample_rate": 96_000}),
    );
    assert_eq!(rendered["sample_rate"], 96_000, "{rendered}");
}

/// The value of the parameter called `name` in a parameter list.
fn param_value(params: &serde_json::Value, name: &str) -> f64 {
    params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {params}"))["value"]
        .as_f64()
        .unwrap()
}

#[test]
fn pitch_correction_and_wet_recording_set_headless() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.pitch_corrector"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let params = client.call(
        "set_pitch_correction",
        json!({"slot": slot, "key": "Bb", "scale": "dorian", "retune_ms": 0.0,
               "humanize": 0.25, "low_latency": true, "range": "soprano"}),
    );
    assert_eq!(param_value(&params, "Key"), 10.0, "{params}");
    assert_eq!(param_value(&params, "Scale"), 7.0);
    assert_eq!(param_value(&params, "Speed"), 0.0);
    assert_eq!(param_value(&params, "Humanize"), 0.25);
    assert_eq!(param_value(&params, "Low latency"), 1.0);
    assert_eq!(param_value(&params, "Range"), 4.0);

    let custom = client.call(
        "set_pitch_correction",
        json!({"slot": slot, "notes": ["C", "Eb", "G"]}),
    );
    assert_eq!(param_value(&custom, "Scale"), 12.0);
    assert_eq!(param_value(&custom, "Note C"), 1.0);
    assert_eq!(param_value(&custom, "Note D#"), 1.0);
    assert_eq!(param_value(&custom, "Note D"), 0.0);
    assert_eq!(param_value(&custom, "Speed"), 0.0, "other settings stay");

    let bad = client.try_call(
        "set_pitch_correction",
        json!({"slot": slot, "scale": "bebop"}),
    );
    assert!(bad.unwrap_err().contains("Dorian"));
    let bad = client.try_call("set_pitch_correction", json!({"slot": slot, "key": "H"}));
    assert!(bad.unwrap_err().contains("not a note"));
    let reverb = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.reverb"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let wrong = client.try_call("set_pitch_correction", json!({"slot": reverb, "key": "C"}));
    assert!(
        wrong
            .unwrap_err()
            .contains("not an openstudio.pitch_corrector")
    );

    for (setting, value) in [
        ("armed", json!(true)),
        ("input", json!(0)),
        ("monitor", json!("auto")),
        ("record_wet", json!(true)),
    ] {
        client.call(
            "set_mixer_track",
            json!({"track": 1, "setting": {"setting": setting, "value": value}}),
        );
    }
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["record_wet"], true, "{track}");
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "record_wet", "value": false}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert!(
        track.get("record_wet").is_none(),
        "dry is the default: {track}"
    );
    let master = client.try_call(
        "set_mixer_track",
        json!({"track": 0, "setting": {"setting": "record_wet", "value": true}}),
    );
    assert!(master.unwrap_err().contains("master"));

    client.call(
        "set_mixer_track",
        json!({"track": 0, "setting": {"setting": "icon", "value": "star"}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 0}));
    assert_eq!(track["icon"], "star", "{track}");
    client.call(
        "set_mixer_track",
        json!({"track": 0, "setting": {"setting": "icon", "value": "none"}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 0}));
    assert!(track.get("icon").is_none(), "none clears it: {track}");
}

#[test]
fn drawbar_starts_from_a_preset_takes_params_and_renders_chords() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let listed = client.call(
        "list_presets",
        json!({"role": "keys", "processor": "openstudio.drawbar"}),
    );
    assert_eq!(
        listed["presets"][0]["processor"], "openstudio.drawbar",
        "{listed}"
    );
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.drawbar", "preset": "Instruments/Drawbar/Late Set"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let by_name = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {params}"))
            .clone()
    };
    assert_eq!(by_name("Percussion")["value"], 1.0, "{params}");
    assert_eq!(by_name("Drawbar 8'")["value"], 8.0, "{params}");
    assert_eq!(by_name("Horn Fast")["unit"], "hz", "{params}");
    for (name, value) in [("Drawbar 4'", 6.0), ("Speed", 1.0)] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": by_name(name)["id"], "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
    }
    // The Speed switch links to a controller like any parameter.
    let speed =
        json!({"target": "processor_param", "owner": owner, "param": by_name("Speed")["id"]});
    client.call("link_controller", json!({"cc": 1, "target": speed}));
    let links = client.call("list_controller_links", json!({}));
    assert_eq!(links["links"][0]["target_exists"], true, "{links}");

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Organ", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 384, "key": 48, "velocity": 0.9},
            {"start": 0, "length": 384, "key": 60, "velocity": 0.9},
            {"start": 0, "length": 384, "key": 64, "velocity": 0.9},
            {"start": 0, "length": 384, "key": 67, "velocity": 0.9}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let left = render_left(&sandbox, &mut client, "drawbar.wav");
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| sample.abs() > 0.05));
}

#[test]
fn tines_starts_from_a_preset_takes_params_and_renders_chords() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let listed = client.call(
        "list_presets",
        json!({"role": "keys", "processor": "openstudio.tines"}),
    );
    assert_eq!(
        listed["presets"][0]["processor"], "openstudio.tines",
        "{listed}"
    );
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.tines", "preset": "Instruments/Tines/Stage Bark"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let by_name = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {params}"))
            .clone()
    };
    assert_eq!(by_name("Bark")["value"], 0.85, "{params}");
    assert_eq!(by_name("Tremolo Rate")["unit"], "hz", "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": by_name("Chorus")["id"], "value": 0.6}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.6, "{set}");

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Keys", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 384, "key": 60, "velocity": 0.9},
            {"start": 0, "length": 384, "key": 64, "velocity": 0.7},
            {"start": 0, "length": 384, "key": 67, "velocity": 0.7},
            {"start": 0, "length": 384, "key": 71, "velocity": 0.6}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let left = render_left(&sandbox, &mut client, "tines.wav");
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| sample.abs() > 0.05));
}

/// Frequency of a steady tone from its rising zero crossings.
fn tone_frequency(samples: &[f32]) -> f64 {
    let crossings: Vec<f64> = samples
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(index, pair)| index as f64 + f64::from(pair[0] / (pair[0] - pair[1])))
        .collect();
    assert!(crossings.len() > 2, "no tone heard");
    let span = crossings[crossings.len() - 1] - crossings[0];
    (crossings.len() - 1) as f64 * 48_000.0 / span
}

#[test]
fn a_note_target_drives_a_pitch_corrector_in_midi_mode() {
    const PITCH_CORRECTOR: &str = "openstudio.pitch_corrector";
    const SYNTH: &str = "openstudio.synth";
    const C5: u64 = 72;
    const C5_HZ: f64 = 523.25;

    let sandbox = Sandbox::new();
    let voice_tone = sandbox.write_tone("Voice.wav", 450.0, 2.0, 0.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let voice = client.call("add_sampler_channel", json!({"sample": voice_tone}))["channel"]
        .as_u64()
        .unwrap();
    let melody = client.call(
        "add_instrument_channel",
        json!({"name": "Melody", "processor": SYNTH}),
    )["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    for (channel, key) in [(voice, 60), (melody, C5)] {
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": 0, "length": BAR_TICKS, "key": key}]}),
        );
    }
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let mixer = client.call("assign_free_mixer_track", json!({"channel": voice}))["track"]
        .as_u64()
        .unwrap();
    let slot = client.call(
        "add_effect",
        json!({"track": mixer, "processor": PITCH_CORRECTOR}),
    )["slot"]
        .as_u64()
        .unwrap();
    let params = client.call(
        "set_pitch_correction",
        json!({"slot": slot, "target": "midi", "no_note": "pass_through",
               "retune_ms": 0.0, "keep_formants": false}),
    );
    assert_eq!(param_value(&params, "Target"), 1.0, "{params}");
    assert_eq!(param_value(&params, "No note"), 1.0);
    let bad = client.try_call(
        "set_pitch_correction",
        json!({"slot": slot, "target": "chord"}),
    );
    assert!(bad.unwrap_err().contains("MIDI"));
    let routed = client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": mixer}}),
    );
    assert_eq!(routed["state"]["voice"]["note_target"], mixer, "{routed}");
    // Only the corrected voice should sound.
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "muted", "value": true}}),
    );

    let left = render_left(&sandbox, &mut client, "midi target.wav");
    let got = tone_frequency(&left[24_000..72_000]);
    let cents = 1_200.0 * (got / C5_HZ).log2();
    assert!(cents.abs() < 10.0, "{got} Hz is {cents} cents from C5");

    let wrong = client.try_call(
        "set_channel",
        json!({"channel": voice, "setting": {"setting": "note_target", "value": mixer}}),
    );
    let wrong = wrong.unwrap_err();
    assert!(wrong.contains("instrument channels only"), "{wrong}");
    let cleared = client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": null}}),
    );
    assert!(
        cleared["state"]["voice"]["note_target"].is_null(),
        "{cleared}"
    );
}

#[test]
fn send_and_effect_slot_automation_drive_a_render() {
    let sandbox = Sandbox::new();
    let pad = sandbox.write_tone("Pad A.wav", 220.0, 3.0, 0.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let channel = client.call("add_sampler_channel", json!({"sample": pad}))["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let playlist_track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": BAR_TICKS, "key": 60}]}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": playlist_track, "pattern": pattern, "start": 0}]}),
    );
    // The pad's track routes to a silent track and sends to a live one, so
    // master hears only the send.
    let source = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
        .as_u64()
        .unwrap();
    let (silent, bus) = (source + 1, source + 2);
    client.call(
        "set_mixer_track",
        json!({"track": silent, "setting": {"setting": "volume", "value": 0.0}}),
    );
    client.call(
        "set_mixer_track",
        json!({"track": source, "setting": {"setting": "route_to", "value": silent}}),
    );

    let missing = client.try_call(
        "create_automation",
        json!({"target": {"target": "send_level", "track": source, "to": bus},
               "points": [{"time": 0, "value": 0.0}, {"time": BAR_TICKS, "value": 0.5}]}),
    );
    assert!(missing.unwrap_err().contains("invalid_argument"));

    client.call(
        "set_mixer_send",
        json!({"track": source, "to": bus, "level": 1.0}),
    );
    let target = json!({"target": "send_level", "track": source, "to": bus});
    let created = client.call(
        "create_automation",
        json!({"target": target,
               "points": [{"time": 0, "value": 0.0}, {"time": BAR_TICKS, "value": 0.5}],
               "place": {"track": playlist_track, "start": 0}}),
    );
    let automation = created["automation"].as_u64().unwrap();
    let detail = client.call("get_automation", json!({"automation": automation}));
    assert_eq!(detail["target"], target, "{detail}");

    let left = render_left(&sandbox, &mut client, "send.wav");
    let rms = |from: usize, to: usize| {
        let window = &left[from..to];
        (window.iter().map(|s| s * s).sum::<f32>() / window.len() as f32).sqrt()
    };
    let (early, late) = (rms(4_000, 20_000), rms(76_000, 92_000));
    assert!(late > 0.01, "late rms {late}");
    assert!(early < late * 0.3, "early {early} late {late}");

    let effect = client.call(
        "add_effect",
        json!({"track": bus, "processor": "openstudio.delay"}),
    );
    let slot = effect["slot"].as_u64().unwrap();
    for kind in ["effect_mix", "effect_enabled"] {
        let target = json!({"target": kind, "slot": slot});
        let created = client.call(
            "create_automation",
            json!({"target": target,
                   "points": [{"time": 0, "value": 1.0}, {"time": BAR_TICKS, "value": 0.0}],
                   "place": {"track": playlist_track, "start": 0}}),
        );
        let automation = created["automation"].as_u64().unwrap();
        let detail = client.call("get_automation", json!({"automation": automation}));
        assert_eq!(detail["target"], target, "{detail}");
    }
    let gone = client.try_call(
        "create_automation",
        json!({"target": {"target": "effect_mix", "slot": 99_999},
               "points": [{"time": 0, "value": 0.0}, {"time": 96, "value": 1.0}]}),
    );
    assert!(gone.is_err());
    render_left(&sandbox, &mut client, "slots.wav");
}

#[test]
fn bellwood_starts_from_a_preset_takes_params_and_renders_a_line() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let listed = client.call(
        "list_presets",
        json!({"role": "bell", "processor": "openstudio.bellwood"}),
    );
    assert_eq!(
        listed["presets"][0]["processor"], "openstudio.bellwood",
        "{listed}"
    );
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.bellwood", "preset": "Instruments/Bellwood/Motor Vibes"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let by_name = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {params}"))
            .clone()
    };
    assert_eq!(by_name("Model")["value"], 1.0, "{params}");
    assert_eq!(by_name("Sustain")["value"], 1.0, "{params}");
    assert_eq!(by_name("Motor Rate")["unit"], "hz", "{params}");
    for (name, value) in [("Hardness", 0.8), ("Sustain", 0.0)] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": by_name(name)["id"], "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
    }

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Mallets", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 96, "key": 69, "velocity": 0.9},
            {"start": 96, "length": 96, "key": 72, "velocity": 0.6},
            {"start": 192, "length": 96, "key": 76, "velocity": 0.8},
            {"start": 288, "length": 96, "key": 81, "velocity": 0.5}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let left = render_left(&sandbox, &mut client, "bellwood.wav");
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| sample.abs() > 0.05));
}

/// Power of `hz` in `samples` at 48 kHz (Goertzel).
fn power_at(samples: &[f32], hz: f64) -> f64 {
    let coeff = 2.0 * (std::f64::consts::TAU * hz / 48_000.0).cos();
    let (mut s1, mut s2) = (0.0_f64, 0.0_f64);
    for sample in samples {
        let s0 = f64::from(*sample) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2) / samples.len() as f64
}

#[test]
fn a_note_target_plays_a_vocoder_in_midi_mode() {
    const VOCODER: &str = "openstudio.vocoder";
    const SYNTH: &str = "openstudio.synth";
    /// The vocoder's `Carrier source` parameter and its MIDI choice.
    const SOURCE: u64 = 12;
    const MIDI: f64 = 2.0;
    /// A3, 220 Hz: its second harmonic sits beside the 450 Hz voice.
    const A3: u64 = 57;

    let sandbox = Sandbox::new();
    let voice_tone = sandbox.write_tone("Voice.wav", 450.0, 2.0, 0.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let voice = client.call("add_sampler_channel", json!({"sample": voice_tone}))["channel"]
        .as_u64()
        .unwrap();
    let melody = client.call(
        "add_instrument_channel",
        json!({"name": "Melody", "processor": SYNTH}),
    )["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    for (channel, key) in [(voice, 60), (melody, A3)] {
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": 0, "length": BAR_TICKS, "key": key}]}),
        );
    }
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let mixer = client.call("assign_free_mixer_track", json!({"channel": voice}))["track"]
        .as_u64()
        .unwrap();
    let slot = client.call("add_effect", json!({"track": mixer, "processor": VOCODER}))["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": SOURCE, "value": MIDI}),
    );
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let source = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == SOURCE)
        .unwrap();
    assert_eq!(source["display"], "MIDI", "{source}");
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": mixer}}),
    );
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "muted", "value": true}}),
    );

    // The voice speaks through the carrier playing A3: its harmonic at
    // 440 Hz, not the voice's own 450 Hz.
    let left = render_left(&sandbox, &mut client, "vocoder midi.wav");
    let window = &left[24_000..72_000];
    let (carrier, voice_pitch) = (power_at(window, 440.0), power_at(window, 450.0));
    assert!(carrier > voice_pitch * 10.0, "{carrier} vs {voice_pitch}");

    // With no notes routed, a MIDI mode vocoder plays nothing.
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": null}}),
    );
    let wav = sandbox.path("vocoder no notes.wav");
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], true, "{rendered}");
}

#[test]
fn user_presets_save_list_star_rename_and_delete() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.triosc", "name": "Keys"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let defaults = client.call("get_processor_params", json!({"owner": owner}));
    let randomized = client.call(
        "randomize_processor",
        json!({"owner": owner, "amount": "wild", "seed": 9}),
    );
    assert_ne!(
        randomized["state"]["params"], defaults["params"],
        "{randomized}"
    );
    for param in randomized["state"]["params"].as_array().unwrap() {
        let value = param["value"].as_f64().unwrap();
        let (min, max) = (
            param["min"].as_f64().unwrap(),
            param["max"].as_f64().unwrap(),
        );
        assert!((min..=max).contains(&value), "{param}");
    }

    let saved = client.call(
        "save_preset",
        json!({"owner": owner, "name": "Odd Keys", "tags": ["Keys", "weird"]}),
    );
    assert_eq!(saved["name"], "Odd Keys", "{saved}");
    let path = saved["path"].as_str().unwrap().to_owned();
    assert!(
        path.starts_with(sandbox.config().to_str().unwrap()),
        "{path}"
    );

    let listed = client.call("list_presets", json!({"source": "user", "tag": "weird"}));
    assert_eq!(listed["total"], 1, "{listed}");
    assert_eq!(listed["presets"][0]["path"], path.as_str());
    assert_eq!(listed["presets"][0]["tags"], json!(["keys", "weird"]));
    let file = json!({"kind": "file", "path": path});
    client.call(
        "edit_preset",
        json!({"preset": file, "change": {"action": "favourite", "favourite": true}}),
    );
    let factory = client.call("list_presets", json!({"processor": "openstudio.triosc"}))["presets"]
        [0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    client.call(
        "edit_preset",
        json!({"preset": factory, "change": {"action": "favourite", "favourite": true}}),
    );
    let starred = client.call("list_presets", json!({"source": "all", "favourites": true}));
    assert_eq!(starred["total"], 2, "{starred}");
    assert!(
        starred["presets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|preset| preset["favourite"] == true),
        "{starred}"
    );

    let renamed = client.call(
        "edit_preset",
        json!({"preset": file, "change": {"action": "rename", "name": "Even Keys"}}),
    );
    let renamed_path = renamed["path"].as_str().unwrap().to_owned();
    assert!(renamed_path.ends_with("Even Keys.ospreset"), "{renamed}");
    client.call(
        "load_preset",
        json!({"owner": owner, "preset": {"kind": "file", "path": renamed_path}}),
    );
    let refused = client
        .try_call(
            "edit_preset",
            json!({"preset": factory, "change": {"action": "delete"}}),
        )
        .unwrap_err();
    assert!(refused.contains("not a user preset"), "{refused}");
    client.call(
        "edit_preset",
        json!({"preset": {"kind": "file", "path": renamed_path}, "change": {"action": "delete"}}),
    );
    let left = client.call("list_presets", json!({"source": "user"}));
    assert_eq!(left["total"], 0, "{left}");
    let hosted = client
        .try_call(
            "randomize_processor",
            json!({"owner": {"owner": "channel", "channel": 999}, "amount": "subtle"}),
        )
        .unwrap_err();
    assert!(!hosted.is_empty());
}

#[test]
fn automation_curves_lfo_fills_and_current_values_work_headless() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "volume", "value": 0.5}}),
    );
    // No points: a bar flat at the track's own volume.
    let created = client.call(
        "create_automation",
        json!({"target": {"target": "mixer_volume", "track": 1}}),
    );
    let automation = created["automation"].as_u64().unwrap();
    let detail = client.call("get_automation", json!({"automation": automation}));
    let points = detail["points"].as_array().unwrap().clone();
    assert_eq!(points.len(), 2, "{detail}");
    assert_eq!(points[0]["value"], points[1]["value"], "{detail}");
    let value = points[0]["value"].as_f64().unwrap();
    assert!(value > 0.0 && value < 1.0, "{detail}");

    // A processor parameter reads its range from the registry.
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.delay"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let param = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": 0}}),
    );
    assert!(param["automation"].as_u64().is_some(), "{param}");

    // The new shapes round trip.
    let shaped = client.call(
        "set_automation_points",
        json!({"automation": automation, "points": [
            {"time": 0, "value": 0.0, "curve": "double", "tension": 0.5},
            {"time": 96, "value": 1.0, "curve": "pulse"},
            {"time": 192, "value": 0.0}]}),
    );
    assert_eq!(shaped["state"]["automation"]["points"], 3, "{shaped}");
    let detail = client.call("get_automation", json!({"automation": automation}));
    assert_eq!(detail["points"][0]["curve"], "double", "{detail}");
    assert_eq!(detail["points"][1]["curve"], "pulse", "{detail}");

    // An LFO over the current points: a square between 0.1 and 0.9.
    client.call(
        "set_automation_points",
        json!({"automation": automation, "lfo": {
            "start": 0, "end": 384, "shape": "square", "rate": 1.0, "amplitude": 0.8}}),
    );
    let detail = client.call("get_automation", json!({"automation": automation}));
    let values: Vec<f64> = detail["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| (point["value"].as_f64().unwrap() * 10.0).round() / 10.0)
        .collect();
    // Edges every half beat, holding the last half into the end.
    assert_eq!(
        values,
        [0.9, 0.1, 0.9, 0.1, 0.9, 0.1, 0.9, 0.1, 0.1],
        "{detail}"
    );
    assert!(
        detail["points"]
            .as_array()
            .unwrap()
            .iter()
            .all(|point| point["curve"] == "hold"),
        "{detail}"
    );

    let error = client
        .try_call(
            "set_automation_points",
            json!({"automation": automation, "lfo": {"start": 0, "end": 384, "rate": 0.0}}),
        )
        .unwrap_err();
    assert!(error.contains("lfo rate"), "{error}");
    let error = client
        .try_call("set_automation_points", json!({"automation": automation}))
        .unwrap_err();
    assert!(error.contains("invalid_argument"), "{error}");
}

#[test]
fn stats_follow_channel_loops() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    common::checks::stats_follow_channel_loops(&mut client, &sandbox);
}

#[test]
fn errors_say_where_and_how() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    common::checks::errors_say_where_and_how(&mut client, &sandbox);
}

#[test]
fn bounce_without_a_file_asks_for_dir() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    common::checks::bounce_without_a_file_asks_for_dir(&mut client);
}

#[test]
fn new_items_read_back_by_name() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    common::checks::new_items_read_back_by_name(&mut client);
}

#[test]
fn flat_second_is_not_the_tonic() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    common::checks::flat_second_is_not_the_tonic(&mut client);
}
