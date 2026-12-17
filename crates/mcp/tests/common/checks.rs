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
