//! Checks that run the same in headless mode and against the fake live app.

use serde_json::{Value, json};

use super::{Client, Sandbox};

fn param<'a>(params: &'a Value, name: &str) -> &'a Value {
    params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {params}"))
}

/// A sampler channel lists the Sampler's parameters and takes a change,
/// becoming an `openstudio.sampler` instrument channel.
pub fn sampler_channel_params(client: &mut Client, sandbox: &Sandbox) {
    let kick = sandbox.write_tone("Param Kick.wav", 60.0, 0.3, 10.0);
    let channel = client.call(
        "add_sampler_channel",
        json!({"sample": kick, "root_key": 48}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&params, "Root Key (MIDI)")["value"], 48.0, "{params}");
    let reverse = param(&params, "Reverse")["id"].clone();
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": reverse, "value": 1.0}),
    );
    assert_eq!(set["state"]["param"]["value"], 1.0, "{set}");
    let snapshot = client.call("project_snapshot", json!({}));
    let entry = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == channel)
        .unwrap()
        .clone();
    assert_eq!(
        entry["source"]["processor"], "openstudio.sampler",
        "{entry}"
    );
    // The instrument channel still takes another file, and keeps the change.
    let snare = sandbox.write_tone("Param Snare.wav", 180.0, 0.2, 10.0);
    let setting = |path: &std::path::Path| json!({"channel": channel, "setting": {"setting": "sample", "value": path}});
    client.call("set_channel", setting(&snare));
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&params, "Reverse")["value"], 1.0, "{params}");
    let missing = client.try_call("set_channel", setting(&sandbox.path("nowhere.wav")));
    assert!(missing.is_err(), "{missing:?}");
}

/// Choice parameters list their labels and take one by name, any case.
pub fn choice_params_take_labels(client: &mut Client) {
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let wave = param(&params, "Wave").clone();
    assert_eq!(wave["choices"], json!(["Saw", "Square", "Sine"]), "{wave}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": wave["id"], "value": "sine"}),
    );
    assert_eq!(set["state"]["param"]["value"], 2.0, "{set}");
    assert_eq!(set["state"]["param"]["display"], "Sine", "{set}");
    let wrong = client
        .try_call(
            "set_processor_param",
            json!({"owner": owner, "param": wave["id"], "value": "triangle"}),
        )
        .unwrap_err();
    assert!(wrong.contains("Saw, Square, Sine"), "{wrong}");
}

/// `add_instrument_channel` and `load_preset` both take a preset as a
/// factory id string or as `{kind, id}`.
pub fn preset_shapes_match(client: &mut Client) {
    let listed = client.call(
        "list_presets",
        json!({"role": "pad", "processor": "openstudio.triosc"}),
    );
    let id = listed["presets"][0]["id"].as_str().unwrap().to_owned();
    let object = json!({"kind": "factory", "id": id});
    let from_object = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.triosc", "preset": object}),
    )["channel"]
        .clone();
    let from_string = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.triosc", "preset": id}),
    )["channel"]
        .clone();
    let read = |client: &mut Client, channel: &Value| {
        client.call(
            "get_processor_params",
            json!({"owner": {"owner": "channel", "channel": channel}}),
        )["params"]
            .clone()
    };
    let expected = read(client, &from_object);
    assert_eq!(read(client, &from_string), expected);
    let plain = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.triosc"}),
    )["channel"]
        .clone();
    let owner = json!({"owner": "channel", "channel": plain});
    client.call("load_preset", json!({"owner": owner, "preset": id}));
    assert_eq!(read(client, &plain), expected);
}

/// `new_project` and `new_from_template` both refuse unsaved changes unless
/// `discard_unsaved` is set, and undoing every step clears `dirty`.
pub fn unsaved_changes_need_discard(client: &mut Client) {
    let template = json!({"kind": "builtin", "name": "house"});
    client.call(
        "new_from_template",
        json!({"template": template, "discard_unsaved": true}),
    );
    let dirty = |client: &mut Client| client.call("connection_status", json!({}))["dirty"].clone();
    assert_eq!(dirty(client), false);
    client.call("set_tempo", json!({"bpm": 100.0}));
    client.call("set_tempo", json!({"bpm": 110.0}));
    assert_eq!(dirty(client), true);
    client.call("undo", json!({}));
    client.call("undo", json!({}));
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["undo_steps"], 0, "{status}");
    assert_eq!(status["dirty"], false, "{status}");

    client.call("set_tempo", json!({"bpm": 120.0}));
    for (tool, args) in [
        ("new_project", json!({})),
        ("new_from_template", json!({"template": template})),
    ] {
        let error = client.try_call(tool, args).unwrap_err();
        assert!(error.contains("discard_unsaved"), "{tool}: {error}");
    }
    client.call(
        "new_project",
        json!({"name": "Fresh", "discard_unsaved": true}),
    );
    assert_eq!(dirty(client), false);
    assert_eq!(
        client.call("project_info", json!({}))["tempo_bpm"],
        studio_core::DEFAULT_TEMPO
    );
}

/// The `empty` template has no channels and no patterns.
pub fn empty_template_is_empty(client: &mut Client) {
    client.call(
        "new_from_template",
        json!({"template": {"kind": "builtin", "name": "empty"}, "discard_unsaved": true}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["channels"], json!([]), "{snapshot}");
    assert_eq!(snapshot["patterns"], json!([]), "{snapshot}");
}

/// `edit_audio_file` without `output` writes into the Renders library
/// folder, and a sampler channel can load the result.
pub fn edits_land_in_renders(client: &mut Client, sandbox: &Sandbox) {
    let source = sandbox.write_tone("Chant.wav", 330.0, 0.3, 4.0);
    let edit = |client: &mut Client| {
        client.call(
            "edit_audio_file",
            json!({"source": source, "ops": [{"op": "reverse"}]}),
        )["path"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let first = edit(client);
    let renders = sandbox.path("cache").join("Renders");
    assert_eq!(
        first,
        renders.join("Chant edit.wav").to_string_lossy(),
        "{first}"
    );
    let second = edit(client);
    assert!(second.ends_with("Chant edit 2.wav"), "{second}");
    assert!(sandbox.lib().join("Chant.wav").is_file());
    assert!(!sandbox.lib().join("Chant edit.wav").exists());
    let added = client.call("add_sampler_channel", json!({"sample": first}));
    assert!(added["channel"].is_u64(), "{added}");
}

/// Numeric parameters carry their unit, choices carry none, and a percent
/// parameter takes a 0 to 1 fraction.
pub fn params_carry_units(client: &mut Client) {
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.floorline"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, unit) in [
        ("Drive", json!("db")),
        ("Split", json!("hz")),
        ("Mix", json!("percent")),
        ("Bias", Value::Null),
        ("Shape", Value::Null),
    ] {
        assert_eq!(param(&params, name)["unit"], unit, "{name}: {params}");
    }
    let mix = param(&params, "Mix")["id"].clone();
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": mix, "value": 0.6}),
    );
    let read = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&read, "Mix")["display"], "60%", "{read}");
    let thump = client.call(
        "get_processor_params",
        json!({"processor": "openstudio.thump"}),
    );
    assert_eq!(param(&thump, "Tune")["unit"], "semitones", "{thump}");
    assert_eq!(param(&thump, "Decay")["unit"], "ms", "{thump}");
}

/// Effect presets made for a style list their genres, a genre filter finds
/// them, and the Floorline, Undertow, Grain Haze and Dust Deck presets load.
pub fn style_effect_presets_load(client: &mut Client) {
    let rage = client.call("list_presets", json!({"genre": "rage", "limit": 500}));
    let ids: Vec<&str> = rage["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|preset| preset["id"].as_str().unwrap())
        .collect();
    for id in [
        "Effects/Shift/Rage Stutter Gate",
        "Effects/Floorline/Rage 808 Grit",
        "Effects/Grain Haze/Rage Octave Cloud",
    ] {
        assert!(ids.contains(&id), "{id} not in {ids:?}");
    }
    let lofi = client.call("list_presets", json!({"genre": "lofi", "limit": 500}));
    let lofi_ids: Vec<&str> = lofi["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|preset| preset["id"].as_str().unwrap())
        .collect();
    for id in [
        "Effects/Dust Deck/Dusty Vinyl",
        "Effects/Dust Deck/Lofi Melody",
    ] {
        assert!(lofi_ids.contains(&id), "{id} not in {lofi_ids:?}");
    }
    for processor in [
        "openstudio.floorline",
        "openstudio.undertow",
        "openstudio.grainhaze",
        "openstudio.dustdeck",
    ] {
        let listed = client.call("list_presets", json!({"processor": processor}));
        let presets = listed["presets"].as_array().unwrap().clone();
        assert!(presets.len() >= 3, "{listed}");
        let slot = client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let defaults = client.call("get_processor_params", json!({"owner": owner}));
        for preset in presets {
            assert!(
                preset["genres"]
                    .as_array()
                    .is_some_and(|genres| !genres.is_empty()),
                "{preset}"
            );
            client.call(
                "load_preset",
                json!({"owner": owner, "preset": preset["id"]}),
            );
            let loaded = client.call("get_processor_params", json!({"owner": owner}));
            assert_ne!(loaded["params"], defaults["params"], "{preset}");
        }
    }
}

/// A genre with its own chain for a role changes `fx_chain`; other roles
/// keep the role's chain.
pub fn genre_chains_place_new_effects(client: &mut Client) {
    let chain = |client: &mut Client, role: &str, genre: Option<&str>| {
        let mut args = json!({"role": role, "limit": 1});
        if let Some(genre) = genre {
            args["genre"] = json!(genre);
        }
        client.call("list_presets", args)["fx_chain"].clone()
    };
    let processors = |chain: &Value| -> Vec<String> {
        chain
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step["processor"].as_str().unwrap().to_owned())
            .collect()
    };
    let plain = chain(client, "sub_bass", None);
    let rage = chain(client, "sub_bass", Some("rage"));
    assert_ne!(rage, plain, "{rage}");
    let jerk_lead = processors(&chain(client, "lead", Some("jerk")));
    assert!(
        jerk_lead.contains(&"openstudio.shift".to_owned()),
        "{jerk_lead:?}"
    );
    let plugg_bell = processors(&chain(client, "bell", Some("plugg")));
    assert!(
        plugg_bell.contains(&"openstudio.undertow".to_owned()),
        "{plugg_bell:?}"
    );
    for (role, genre) in [("pluck", "lofi"), ("bell", "trap")] {
        let dusty = processors(&chain(client, role, Some(genre)));
        assert!(
            dusty.contains(&"openstudio.dustdeck".to_owned()),
            "{genre} {role}: {dusty:?}"
        );
    }
    let ambient_pad = processors(&chain(client, "pad", Some("ambient")));
    assert!(
        ambient_pad.contains(&"openstudio.grainhaze".to_owned()),
        "{ambient_pad:?}"
    );
    assert_eq!(
        chain(client, "kick", Some("rage")),
        chain(client, "kick", None)
    );
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth", "mixer_track": 2}),
    );
    assert!(channel["channel"].is_u64(), "{channel}");
    for step in chain(client, "lead", Some("rage")).as_array().unwrap() {
        let slot = client.call(
            "add_effect",
            json!({"track": 2, "processor": step["processor"]}),
        )["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        for (name, value) in step["params"].as_object().unwrap() {
            let id = param(&params, name)["id"].clone();
            client.call(
                "set_processor_param",
                json!({"owner": owner, "param": id, "value": value}),
            );
        }
        let read = client.call("get_processor_params", json!({"owner": owner}));
        for (name, value) in step["params"].as_object().unwrap() {
            let got = param(&read, name)["value"].as_f64().unwrap();
            assert!(
                (got - value.as_f64().unwrap()).abs() < 1e-6,
                "{name}: {read}"
            );
        }
    }
}

/// The Prism rage presets by role, as `list_presets` should rank them.
const PRISM_RAGE: [(&str, &[&str]); 4] = [
    (
        "lead",
        &[
            "Neon Riot Supersaw",
            "Hyper Smear Lead",
            "Scorch Glide Lead",
            "Tar Slide Lead",
            "Frost Spire Bell Lead",
            "Crimson Buzz Lead",
            "Grave Hum Synth",
        ],
    ),
    (
        "pluck",
        &["Shard Saw Pluck", "Laser Tick Pluck", "Opal Glass Bell"],
    ),
    (
        "stab",
        &["Gate Bait Chords", "Bent Halo Stab", "Dive Hook Stab"],
    ),
    ("arp", &["Sixteenth Gate Stack", "Fever Saw Arp"]),
];

/// Every Prism rage preset is listed for its role under rage and trap with
/// the default limit, and loads onto a Prism channel.
pub fn prism_rage_presets_list_and_load(client: &mut Client) {
    for (role, names) in PRISM_RAGE {
        for genre in ["rage", "trap"] {
            let listed = client.call("list_presets", json!({"role": role, "genre": genre}));
            let ids: Vec<&str> = listed["presets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|preset| preset["id"].as_str().unwrap())
                .collect();
            for name in names {
                let id = format!("Instruments/Prism/{name}");
                assert!(
                    ids.contains(&id.as_str()),
                    "{id} not in {role} {genre}: {ids:?}"
                );
            }
        }
    }
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let defaults = client.call("get_processor_params", json!({"owner": owner}));
    for (_, names) in PRISM_RAGE {
        for name in names {
            let id = format!("Instruments/Prism/{name}");
            client.call("load_preset", json!({"owner": owner, "preset": id}));
            let loaded = client.call("get_processor_params", json!({"owner": owner}));
            assert_ne!(loaded["params"], defaults["params"], "{id}");
        }
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&params, "Glide")["value"], 0.0, "{params}");
    client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Prism/Scorch Glide Lead"}),
    );
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&params, "Glide")["value"], 140.0, "{params}");
    assert_eq!(param(&params, "Voice Mode")["value"], 2.0, "{params}");
}

/// Genre pack presets a song planner picks, by role and genre: each is
/// listed under its genre and loads onto a channel of its processor.
const GENRE_PACK: [(&str, &str, &str, &str); 4] = [
    (
        "sub_bass",
        "drill",
        "openstudio.thump",
        "Instruments/Thump/Drill Slide 808",
    ),
    (
        "bass",
        "dnb",
        "openstudio.stack",
        "Instruments/Stack/DnB Reese Bass",
    ),
    (
        "kick",
        "jersey_club",
        "openstudio.kick",
        "Instruments/Bass Drum/Jersey Club Kick",
    ),
    (
        "sub_bass",
        "uk_jerk",
        "openstudio.thump",
        "Instruments/Thump/UK Jerk Held 808",
    ),
];

/// The genre pack lists under its genres and loads with `load_preset`, and
/// drill gets its own 808 chain.
pub fn genre_pack_presets_list_and_load(client: &mut Client) {
    for (role, genre, processor, id) in GENRE_PACK {
        let listed = client.call("list_presets", json!({"role": role, "genre": genre}));
        let ids: Vec<&str> = listed["presets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|preset| preset["id"].as_str().unwrap())
            .collect();
        assert!(ids.contains(&id), "{id} not in {role} {genre}: {ids:?}");
        let channel =
            client.call("add_instrument_channel", json!({"processor": processor}))["channel"]
                .as_u64()
                .unwrap();
        let owner = json!({"owner": "channel", "channel": channel});
        let defaults = client.call("get_processor_params", json!({"owner": owner}));
        client.call("load_preset", json!({"owner": owner, "preset": id}));
        let loaded = client.call("get_processor_params", json!({"owner": owner}));
        assert_ne!(loaded["params"], defaults["params"], "{id}");
    }
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.thump", "preset": "Instruments/Thump/Drill Slide 808"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let params = client.call(
        "get_processor_params",
        json!({"owner": {"owner": "channel", "channel": channel}}),
    );
    assert_eq!(param(&params, "Glide")["value"], 140.0, "{params}");
    assert_eq!(param(&params, "Glide Mode")["value"], 1.0, "{params}");
    let chain = |client: &mut Client, genre: Option<&str>| {
        let mut args = json!({"role": "sub_bass", "limit": 1});
        if let Some(genre) = genre {
            args["genre"] = json!(genre);
        }
        client.call("list_presets", args)["fx_chain"].clone()
    };
    let drill = chain(client, Some("drill"));
    assert_ne!(drill, chain(client, None), "{drill}");
}

/// `import_flp` reads an FL Studio project into an untitled project that
/// saves as .osp, and refuses bad paths and unsaved changes.
pub fn flp_import_opens_untitled(client: &mut Client, sandbox: &Sandbox) {
    // The sample sits beside the .flp, where the import looks for it.
    sandbox.write_tone("Kick.wav", 60.0, 0.3, 8.0);
    let flp = sandbox.lib().join("Old song.flp");
    super::write_flp(&flp, "C:\\Program Files\\Samples\\Kick.wav");
    client.call("new_project", json!({"discard_unsaved": true}));
    let imported = client.call("import_flp", json!({"path": flp}));
    assert_eq!(imported["channels"], 2, "{imported}");
    assert_eq!(imported["patterns"], 1, "{imported}");
    assert_eq!(imported["clips"], 1, "{imported}");
    assert_eq!(imported["missing_samples"], json!([]), "{imported}");
    let warnings = imported["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|line| line.as_str().unwrap().contains("3x Osc")),
        "{imported}"
    );
    let info = client.call("project_info", json!({}));
    assert_eq!(info["tempo_bpm"], 120.0, "{info}");
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["path"], json!(null), "{status}");
    assert_eq!(status["dirty"], false, "{status}");
    let snapshot = client.call("project_snapshot", json!({}));
    let names: Vec<_> = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|channel| channel["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["Kick", "Lead"], "{snapshot}");

    for (path, expected) in [
        (json!("Old song.flp"), "absolute"),
        (json!(sandbox.path("song.osp")), "must end in .flp"),
        (json!(sandbox.path("gone.flp")), "does not exist"),
    ] {
        let error = client
            .try_call("import_flp", json!({"path": path}))
            .unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    client.call("set_tempo", json!({"bpm": 90.0}));
    let unsaved = client
        .try_call("import_flp", json!({"path": flp}))
        .unwrap_err();
    assert!(unsaved.contains("discard_unsaved"), "{unsaved}");
    client.call("import_flp", json!({"path": flp, "discard_unsaved": true}));
    let saved = sandbox.path("Old song.osp");
    client.call("save_project", json!({"path": saved}));
    assert!(saved.is_file());
}

/// `import_flp` gives a missing FL factory drum sample a bundled stand-in:
/// it is not listed as missing, and a warning names the stand-in.
pub fn flp_import_stands_in_for_factory_samples(client: &mut Client, sandbox: &Sandbox) {
    let flp = sandbox.lib().join("Factory song.flp");
    super::write_flp(&flp, "\\Patches\\Packs\\Drums\\Kick_9.wav");
    client.call("new_project", json!({"discard_unsaved": true}));
    let imported = client.call("import_flp", json!({"path": flp}));
    assert_eq!(imported["missing_samples"], json!([]), "{imported}");
    let warnings = imported["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|line| {
            let line = line.as_str().unwrap();
            line.contains("comes with FL Studio") && line.contains("Kick - Deep")
        }),
        "{imported}"
    );
}

/// The vocoder on a voice insert plays a synth sent to its sidechain: with
/// the sidechain carrier and no send it is silent, a sidechain send makes it
/// talk, and the internal carrier talks with no routing at all. The synth's
/// own insert goes to a muted bus, so only the vocoder can be heard.
pub fn vocoder_talks_through_a_sidechain_synth(client: &mut Client, sandbox: &Sandbox) {
    let voice = sandbox.write_tone("Voice.wav", 660.0, 2.0, 0.0);
    client.call("set_tempo", json!({"bpm": 120.0}));
    let voice_channel = client.call("add_sampler_channel", json!({"sample": voice}))["channel"]
        .as_u64()
        .unwrap();
    let synth_channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    for (channel, key) in [(voice_channel, 60), (synth_channel, 45)] {
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel,
                   "notes": [{"start": 0, "length": 384, "key": key}]}),
        );
    }
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let assign = |client: &mut Client, channel: u64| {
        client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
            .as_u64()
            .unwrap()
    };
    let (voice_track, synth_track) = (assign(client, voice_channel), assign(client, synth_channel));
    let muted = synth_track + 1;
    client.call(
        "set_mixer_track",
        json!({"track": muted, "setting": {"setting": "volume", "value": 0.0}}),
    );
    client.call(
        "set_mixer_track",
        json!({"track": synth_track, "setting": {"setting": "route_to", "value": muted}}),
    );
    let slot = client.call(
        "add_effect",
        json!({"track": voice_track, "processor": "openstudio.vocoder"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let source = param(&params, "Carrier source")["id"].clone();
    let bands = param(&params, "Bands")["id"].clone();
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": bands, "value": 3.0}),
    );
    let picked = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": source, "value": 1.0}),
    );
    assert_eq!(picked["state"]["param"]["display"], "Sidechain", "{picked}");

    let render = |client: &mut Client, name: &str| {
        client.call(
            "render_wav",
            json!({"path": sandbox.path(name), "tail": "cut"}),
        )
    };
    let unkeyed = render(client, "vocoder unkeyed.wav");
    assert_eq!(unkeyed["silent"], true, "{unkeyed}");

    client.call(
        "set_mixer_send",
        json!({"track": synth_track, "to": voice_track, "level": 1.0, "sidechain": true}),
    );
    let keyed = render(client, "vocoder keyed.wav");
    assert_eq!(keyed["silent"], false, "{keyed}");
    assert!(keyed["peak"].as_f64().unwrap() > 0.01, "{keyed}");

    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": source, "value": 0.0}),
    );
    let internal = render(client, "vocoder internal.wav");
    assert_eq!(internal["silent"], false, "{internal}");
}

/// `transform_notes` runs piano roll tools on a filtered lane, each as one
/// undo step, and reads the lane back.
pub fn note_tools_edit_a_lane(client: &mut Client) {
    let pattern = client.call("create_pattern", json!({"name": "Tools"}))["pattern"]
        .as_u64()
        .unwrap();
    let channel = client.call("project_snapshot", json!({}))["channels"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 96, "key": 60},
            {"start": 0, "length": 96, "key": 64},
            {"start": 0, "length": 96, "key": 67},
            {"start": 100, "length": 20, "key": 61}
        ]}),
    );
    let lane = |client: &mut Client| -> Vec<(u64, u64)> {
        let detail = client.call("get_pattern", json!({"pattern": pattern}));
        let mut notes: Vec<(u64, u64)> = detail["lanes"][0]["notes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| (n["start"].as_u64().unwrap(), n["key"].as_u64().unwrap()))
            .collect();
        notes.sort_unstable();
        notes
    };
    let before = lane(client);

    // Quantize only the off-grid note: keys 61 to 61.
    let quantized = client.call(
        "transform_notes",
        json!({"pattern": pattern, "channel": channel, "where": {"keys": [61, 61]},
               "tool": {"kind": "quantize", "grid": 96}}),
    );
    assert_eq!(quantized["changed"], 1, "{quantized}");
    assert_eq!(quantized["state"]["lane"]["notes"], 4, "{quantized}");
    assert!(lane(client).contains(&(96, 61)));

    let arpeggio = client.call(
        "transform_notes",
        json!({"pattern": pattern, "channel": channel,
               "selection": {"select": "range", "start": 0, "end": 1},
               "tool": {"kind": "arpeggiate", "step": 24, "direction": "down"}}),
    );
    assert_eq!(arpeggio["removed"], 3, "{arpeggio}");
    assert_eq!(arpeggio["added"].as_array().unwrap().len(), 4, "{arpeggio}");
    let keys: Vec<u64> = lane(client)
        .into_iter()
        .filter(|(start, _)| *start < 96)
        .map(|(_, key)| key)
        .collect();
    assert_eq!(keys, [67, 64, 60, 67]);

    client.call("undo", json!({}));
    client.call("undo", json!({}));
    assert_eq!(lane(client), before);

    let refused = client.try_call(
        "transform_notes",
        json!({"pattern": pattern, "channel": channel,
               "tool": {"kind": "quantize", "strength": 150}}),
    );
    assert!(refused.unwrap_err().contains("strength 150"));
}

/// Adds a sampler channel for a new tone and returns its id.
fn tone_channel(client: &mut Client, sandbox: &Sandbox, name: &str) -> u64 {
    let tone = sandbox.write_tone(name, 220.0, 0.5, 0.0);
    sandbox.write_library_config();
    client.call("add_sampler_channel", json!({"sample": tone}))["channel"]
        .as_u64()
        .unwrap()
}

/// `pattern_stats` counts what a channel with `loop_steps` plays: its first
/// steps again and again, not the silent ones after them.
pub fn stats_follow_channel_loops(client: &mut Client, sandbox: &Sandbox) {
    let hat = tone_channel(client, sandbox, "Hat Loop.wav");
    let pattern = client.call(
        "create_pattern",
        json!({"name": "Poly", "length_steps": 16}),
    )["pattern"]
        .as_u64()
        .unwrap();
    // Steps 0 and 4 to 15; only steps 0 to 2 play, five times and a bit.
    let steps: Vec<bool> = (0..16).map(|step| step == 0 || step > 3).collect();
    client.call(
        "set_steps",
        json!({"pattern": pattern, "channel": hat, "steps": steps}),
    );
    client.call(
        "set_channel",
        json!({"channel": hat, "setting": {"setting": "loop_steps", "value": 3}}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0, "length": 768}]}),
    );
    let stats = client.call("pattern_stats", json!({"pattern": pattern}));
    let lane = &stats["patterns"][0]["lanes"][0];
    // Steps 0, 3, 6, 9, 12 and 15.
    assert_eq!(lane["hits"], 6, "{stats}");
    assert_eq!(lane["common_steps"][1]["step"], 3, "{stats}");
    assert_eq!(stats["sections"][0]["hits_per_bar"], 6.0, "{stats}");
}

/// Errors name the bad value's place, plain ids and the way out.
pub fn errors_say_where_and_how(client: &mut Client, sandbox: &Sandbox) {
    let channel = tone_channel(client, sandbox, "Error Tone.wav");
    // Live planning tools read the saved file.
    client.call("save_project", json!({"path": sandbox.path("errors.osp")}));
    let mut fails = |tool: &str, args: Value, parts: &[&str]| {
        let error = client.try_call(tool, args).unwrap_err();
        for part in parts {
            assert!(error.contains(part), "{tool}: no {part:?} in {error}");
        }
        assert!(!error.contains("Id("), "{tool}: {error}");
        error
    };
    let owner = json!({"owner": "channel", "channel": channel});
    let plain = format!("channel {channel} plays its sample without a processor");
    for (tool, args) in [
        (
            "randomize_processor",
            json!({"owner": owner, "amount": "subtle"}),
        ),
        ("save_preset", json!({"owner": owner, "name": "Nope"})),
        (
            "load_preset",
            json!({"owner": owner, "preset": "Instruments/Synth/Pluck Lead"}),
        ),
    ] {
        fails(tool, args, &[&plain, "set_processor_param"]);
    }
    fails(
        "dump_slices",
        json!({"channel": channel, "pattern": 5}),
        &[&format!(
            "channel {channel} is not played by the openstudio.slicer"
        )],
    );
    fails(
        "set_time_marker",
        json!({"marker": 9999, "name": "x"}),
        &["marker 9999 not found"],
    );
    fails(
        "transform_notes",
        json!({"channel": channel, "pattern": 5, "tool": {"kind": "quantize", "grid": 0}}),
        &["grid 0 is below the smallest, 2 ticks"],
    );
    fails(
        "create_automation",
        json!({"target": {"target": "send_level", "track": 2, "to": 9}}),
        &["track 2 has no send to track 9", "set_mixer_send"],
    );
    fails(
        "write_notes",
        json!({"channel": channel, "pattern": 5, "notes": [
            {"start": 0, "length": 24, "key": 60}, {"start": 1.5, "length": 24, "key": 60}]}),
        &["(at notes[1].start)", "input schema"],
    );
    // The arguments fit the schema, so it is not to blame.
    let semantic = fails(
        "fit_audio_clip_to_tempo",
        json!({"clip": 9999}),
        &["clip 9999 not found"],
    );
    assert!(!semantic.contains("input schema"), "{semantic}");
}

/// Bouncing with no project file asks for `dir`, the argument it has.
pub fn bounce_without_a_file_asks_for_dir(client: &mut Client) {
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let error = client
        .try_call(
            "bounce_pattern",
            json!({"pattern": 5, "track": track, "start": 0}),
        )
        .unwrap_err();
    assert!(error.contains("pass dir"), "{error}");
}

/// A built-in instrument added without a name gets its display name, not
/// its id, and a re-pointed clip is read back.
pub fn new_items_read_back_by_name(client: &mut Client) {
    let added = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.wavetable"}),
    );
    assert_eq!(added["state"]["name"], "Wavetable", "{added}");
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let clip = client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": 5, "start": 0}]}),
    )["clips"][0]
        .clone();
    let moved = client.call(
        "set_clip_source",
        json!({"clip": clip, "source": {"type": "pattern", "pattern": 5, "offset": 96}}),
    );
    assert_eq!(
        moved["state"]["clips"][0]["source"]["offset"], 96,
        "{moved}"
    );
}

/// `bII` is the flat second in every mode, not the tonic.
pub fn flat_second_is_not_the_tonic(client: &mut Client) {
    let chords = client.call(
        "chord_progression",
        json!({"key": {"root": "C", "scale": "phrygian"}, "numerals": "i-bII"}),
    );
    assert_eq!(chords["chord_names"], json!(["Cm", "C#"]), "{chords}");
}

/// A four-bar beat of two instruments that `song_to_check` builds.
struct Checked {
    lead: u64,
    lead_track: u64,
    pattern: u64,
}

/// A loud pad and a lead with a note a semitone off it, saved to a file so
/// live mode can read it.
fn song_to_check(client: &mut Client, sandbox: &Sandbox) -> Checked {
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].as_u64().unwrap();
    let track = snapshot["tracks"][0]["id"].as_u64().unwrap();
    let mut add = |name: &str, key: u64, volume: f64| {
        let channel = client.call(
            "add_instrument_channel",
            json!({"processor": "openstudio.synth", "name": name}),
        )["channel"]
            .as_u64()
            .unwrap();
        let notes: Vec<_> = (0..4)
            .map(|bar| json!({"start": bar * 384, "length": 384, "key": key + bar % 2 * 2}))
            .collect();
        client.call(
            "write_notes",
            json!({"pattern": pattern, "channel": channel, "notes": notes}),
        );
        let insert = client.call("assign_free_mixer_track", json!({"channel": channel}))["track"]
            .as_u64()
            .unwrap();
        client.call(
            "set_mixer_track",
            json!({"track": insert, "setting": {"setting": "volume", "value": volume}}),
        );
        (channel, insert)
    };
    add("Pad", 60, 0.8);
    let (lead, lead_track) = add("Lead", 61, 0.02);
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    client.call("save_project", json!({"path": sandbox.path("check.osp")}));
    Checked {
        lead,
        lead_track,
        pattern,
    }
}

fn found(result: &Value, text: &str) -> bool {
    result["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["found"].as_str().unwrap().contains(text))
}

/// `check_mix` hears a lead turned far down as covered and says which fader
/// to move; raising it clears the finding.
pub fn check_mix_finds_a_buried_lead(client: &mut Client, sandbox: &Sandbox) {
    let song = song_to_check(client, sandbox);
    let read = client.call("check_mix", json!({}));
    assert!(found(&read, "the lead is covered"), "{read}");
    let lead = |read: &Value| {
        read["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|track| track["track"] == song.lead_track)
            .unwrap()
            .clone()
    };
    assert_eq!(lead(&read)["role"], "lead", "{read}");
    client.call(
        "set_mixer_track",
        json!({"track": song.lead_track, "setting": {"setting": "volume", "value": 1.0}}),
    );
    client.call("save_project", json!({}));
    let after = client.call("check_mix", json!({"bars": {"first": 1, "count": 2}}));
    assert!(!found(&after, "the lead is covered"), "{after}");
    let heard = |read: &Value| lead(read)["heard"].as_f64().unwrap();
    assert!(heard(&after) > heard(&read) + 0.3, "{read} {after}");
    let bad = client.try_call("check_mix", json!({"lead": [99]}));
    assert!(bad.unwrap_err().contains("99"));
}

/// `check_notes` names the semitone clash of two lanes and leaves it alone
/// once the note moved.
pub fn check_notes_finds_a_clash(client: &mut Client, sandbox: &Sandbox) {
    let song = song_to_check(client, sandbox);
    let args = json!({"patterns": [song.pattern], "key": {"root": "C", "scale": "major"}});
    let read = client.call("check_notes", args.clone());
    assert!(found(&read, "grind for 4.0 beats"), "{read}");
    assert!(found(&read, "outside C major"), "{read}");
    assert_eq!(read["lanes"][0]["grid"][0], "x---------------", "{read}");
    assert_eq!(read["lanes"][0]["intervals"], "| +2 | -2 | +2", "{read}");
    let notes: Vec<_> = (0..4)
        .map(|bar| json!({"start": bar * 384 + 24, "length": 48, "key": 67 + bar}))
        .collect();
    client.call(
        "write_notes",
        json!({"pattern": song.pattern, "channel": song.lead, "notes": notes, "mode": "replace_lane"}),
    );
    let after = client.call("check_notes", args);
    assert!(!found(&after, "grind"), "{after}");
    assert!(
        client
            .try_call("check_notes", json!({"patterns": []}))
            .is_err()
    );
}

/// `audition_sounds` hears where a sound is in pitch and level, and leaves
/// the project as it was.
pub fn audition_measures_sounds(client: &mut Client, sandbox: &Sandbox) {
    let tone = sandbox.write_tone("Tone A3.wav", 220.0, 1.5, 0.0);
    sandbox.write_library_config();
    let song = song_to_check(client, sandbox);
    let before = client.call("project_snapshot", json!({}));
    let read = client.call(
        "audition_sounds",
        json!({"sounds": [{"sample": tone}, {"channel": song.lead}], "keys": [60, 72]}),
    );
    let sounds = read["sounds"].as_array().unwrap();
    assert_eq!(sounds.len(), 2);
    // The tone sounds at its own pitch on key 60 and an octave up on 72.
    assert_eq!(sounds[0]["pitch"][0]["sounds"], "A3", "{read}");
    assert_eq!(sounds[0]["pitch"][1]["sounds"], "A4", "{read}");
    assert_eq!(sounds[1]["pitch"][0]["octaves_off"], 0.0, "{read}");
    let level = sounds[0]["lufs"].as_f64().unwrap();
    let gain = sounds[0]["gain_to_match_db"].as_f64().unwrap();
    assert!((level + gain + 20.0).abs() < 0.11, "{read}");
    assert_eq!(client.call("project_snapshot", json!({})), before);
    let bad = client.try_call("audition_sounds", json!({"sounds": [{"preset": "nope"}]}));
    assert!(bad.unwrap_err().contains("list_presets"));
}

/// `view_audio` writes a PNG and hands the same picture to the model.
pub fn view_audio_returns_a_picture(client: &mut Client, sandbox: &Sandbox) {
    let tone = sandbox.write_tone("Look.wav", 440.0, 1.0, 1.0);
    song_to_check(client, sandbox);
    let output = sandbox.path("look.png");
    let result = client.request(
        "tools/call",
        json!({"name": "view_audio", "arguments": {
            "project": true, "files": [{"path": tone}], "output": output,
        }}),
    );
    let blocks = result["content"].as_array().unwrap();
    assert_eq!(blocks.len(), 2, "{}", blocks[0]);
    assert_eq!(blocks[1]["type"], "image");
    assert_eq!(blocks[1]["mimeType"], "image/png");
    // The PNG signature in base64.
    assert!(
        blocks[1]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo")
    );
    let written = std::fs::read(&output).unwrap();
    assert!(written.starts_with(b"\x89PNG"));
    let bad = json!({"files": [{"path": sandbox.path("none.wav")}]});
    assert!(client.try_call("view_audio", bad).is_err());
}

/// `set_processor_params` sets knobs by name in one step, and a wrong name
/// changes none and lists close ones.
pub fn params_set_by_name(client: &mut Client) {
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.delay"}),
    )["slot"]
        .clone();
    let owner = json!({"owner": "effect", "track": 1, "slot": slot});
    let set = client.call(
        "set_processor_params",
        json!({"owner": owner, "params": {"mix": 0.2, "Sync": "1/8D"}}),
    );
    assert_eq!(set["params"].as_array().unwrap().len(), 2, "{set}");
    let shown = |client: &mut Client, name: &str| {
        client.call("get_processor_params", json!({"owner": owner}))["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap()["display"]
            .clone()
    };
    assert_eq!(shown(client, "Mix"), "20%");
    assert_eq!(shown(client, "Sync"), "1/8D");
    let wrong = client.try_call(
        "set_processor_params",
        json!({"owner": owner, "params": {"Feedback": 0.9, "Wet mix": 0.5}}),
    );
    let error = wrong.unwrap_err();
    assert!(
        error.contains("Wet mix") && error.contains("there is Mix"),
        "{error}"
    );
    assert_eq!(shown(client, "Feedback"), "40%");
}
