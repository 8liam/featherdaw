//! Chain edits and reads through a headless session, which checks them
//! against the registry before they are applied.

#![allow(clippy::panic, reason = "test")]

use std::sync::Arc;

use serde_json::json;
use studio_core::{MixerTrackIndex, ProcessorKey};
use studio_plugin::builtin::{COMPRESSOR_ID, SYNTH_ID, WEAVE_ID, WEAVE_SYNTH_ID};
use studio_plugin::chain::NodeId;
use studio_plugin::{ParamId, Registry};

use super::*;
use crate::catalog::CatalogQuery;
use crate::command::{ChainOp, Command};
use crate::error::{ControlError, Invalid};
use crate::model::{PortSpec, ProcessorOwner};
use crate::protocol::RequestPayload;
use crate::view::{ChainNodeKind, ChainView, Response};

/// A session with `processor` on insert 1.
fn session(processor: &str) -> (Session, ProcessorOwner) {
    let mut session = Session::new(Arc::new(Registry::with_builtins()));
    let added = session
        .handle(RequestPayload::Command(Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: processor.into(),
            index: None,
        }))
        .unwrap();
    let Response::EffectAdded { slot } = added else {
        panic!("unexpected {added:?}");
    };
    (session, ProcessorOwner::Effect { slot })
}

/// Ops as a client writes them.
fn ops(value: serde_json::Value) -> Vec<ChainOp> {
    serde_json::from_value(value).unwrap()
}

fn edit(
    session: &mut Session,
    owner: ProcessorOwner,
    value: serde_json::Value,
) -> Result<Response, ControlError> {
    session.handle(RequestPayload::Command(Command::EditChain {
        owner,
        ops: ops(value),
    }))
}

fn read(session: &mut Session, owner: ProcessorOwner) -> ChainView {
    match session.handle(RequestPayload::Catalog(CatalogQuery::Chain { owner })) {
        Ok(Response::Chain(view)) => view,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn ops_build_a_chain_in_one_undo_step() {
    let (mut session, owner) = session(WEAVE_ID);
    let edited = edit(
        &mut session,
        owner,
        json!([
            {"op": "add", "processor": COMPRESSOR_ID},
            {"op": "add", "processor": "openstudio.delay", "node": 7},
            {"op": "connect", "from": 0, "to": 2, "gain_db": -3},
            {"op": "connect", "from": 2, "to": 1},
            {"op": "connect", "from": 0, "to": 7},
            {"op": "connect", "from": 7, "to": 1, "gain_db": -9},
            {"op": "set", "node": 7, "mix": 0.5, "at": [300, 40]},
            {"op": "param", "node": 2, "param": 1, "value": 8},
            {"op": "map", "macro": 1, "node": 2, "param": 0, "min": 1, "max": 0.25,
             "curve": "slow_start"},
            {"op": "name", "macro": 1, "name": "Squash"},
        ]),
    )
    .unwrap();
    assert_eq!(edited, Response::ChainEdited { added: vec![2, 7] });
    let view = read(&mut session, owner);
    assert_eq!(view.nodes.len(), 4);
    // The straight cable of a new chain is still there.
    assert_eq!(view.cables.len(), 5);
    let ChainNodeKind::Plugin { params, .. } = &view.nodes[2].kind else {
        panic!("unexpected {:?}", view.nodes[2]);
    };
    let names: Vec<&str> = params.iter().map(|param| param.name.as_str()).collect();
    assert_eq!(names, ["Threshold", "Ratio"]);
    let ChainNodeKind::Plugin { mix, .. } = &view.nodes[3].kind else {
        panic!("unexpected {:?}", view.nodes[3]);
    };
    assert_eq!(*mix, 0.5);
    assert_eq!(view.nodes[3].at, [300.0, 40.0]);
    assert_eq!(view.macros[0].name, "Squash");
    assert_eq!(view.macros[0].links[0].min, 1.0);
    // The macro is an ordinary parameter of the owner.
    let params = session
        .handle(RequestPayload::Catalog(CatalogQuery::OwnerParams { owner }))
        .unwrap();
    let Response::Params { params } = params else {
        panic!("unexpected {params:?}");
    };
    assert_eq!(params[0].name, "M1 Squash");
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert_eq!(read(&mut session, owner).nodes.len(), 2);
}

#[test]
fn a_refused_op_names_its_place_and_changes_nothing() {
    let (mut session, owner) = session(WEAVE_ID);
    let before = session.project().clone();
    let add = json!({"op": "add", "processor": COMPRESSOR_ID});
    for (bad, reason) in [
        (
            json!({"op": "connect", "from": 2, "to": 2}),
            "ops[1]: a cable",
        ),
        (
            json!({"op": "remove", "node": 9}),
            "ops[1]: the chain has no",
        ),
        (json!({"op": "remove", "node": 1}), "cannot be removed"),
        (json!({"op": "add"}), "processor, preset or both"),
        (json!({"op": "add", "processor": "clap:gone"}), "clap:gone"),
        (json!({"op": "add", "processor": WEAVE_ID}), "another chain"),
        (json!({"op": "add", "preset": "Nope"}), "Nope"),
        (
            json!({"op": "param", "node": 2, "param": 1, "value": 99}),
            "99",
        ),
        (
            json!({"op": "param", "node": 2, "param": 77, "value": 0}),
            "77",
        ),
        (
            json!({"op": "map", "macro": 1, "node": 2, "param": 77}),
            "77",
        ),
        (
            json!({"op": "map", "macro": 9, "node": 2, "param": 0}),
            "macro 9",
        ),
        (
            json!({"op": "map", "macro": 0, "node": 2, "param": 0}),
            "macro 0",
        ),
        (
            json!({"op": "map", "macro": 1, "node": 2, "param": 0, "max": 3}),
            "outside 0 to 1",
        ),
    ] {
        let error = edit(&mut session, owner, json!([add, bad])).unwrap_err();
        assert!(error.to_string().contains(reason), "{bad}: {error}");
        assert_eq!(*session.project(), before, "{bad}");
    }
    assert!(matches!(
        edit(&mut session, owner, json!([])),
        Err(ControlError::Invalid(Invalid::NoChainOps))
    ));
}

#[test]
fn instruments_take_notes_and_no_audio() {
    let (mut session, owner) = session(WEAVE_ID);
    let synth = json!({"op": "add", "processor": SYNTH_ID});
    let error = edit(
        &mut session,
        owner,
        json!([synth, {"op": "connect", "from": 0, "to": 2}]),
    )
    .unwrap_err();
    assert!(error.to_string().contains("takes no audio"), "{error}");
    edit(
        &mut session,
        owner,
        json!([
            synth,
            {"op": "keys", "low": 48, "transpose": 12},
            {"op": "connect", "from": 0, "to": 3},
            {"op": "connect", "from": 3, "to": 2},
            {"op": "connect", "from": 0, "to": 2, "to_port": "notes"},
            {"op": "connect", "from": 2, "to": 1},
        ]),
    )
    .unwrap();
    let view = read(&mut session, owner);
    let notes = view
        .cables
        .iter()
        .filter(|cable| cable.to_port == PortSpec::Notes)
        .count();
    assert_eq!(notes, 3);
    // The same op changes a node that is there.
    let changed = edit(
        &mut session,
        owner,
        json!([{"op": "keys", "node": 3, "high": 60}]),
    )
    .unwrap();
    assert_eq!(changed, Response::ChainEdited { added: Vec::new() });
    let keys = read(&mut session, owner).nodes[3].kind.clone();
    assert_eq!(
        keys,
        ChainNodeKind::Keys {
            low: 0,
            high: 60,
            transpose: 0
        }
    );
}

#[test]
fn a_factory_preset_becomes_a_node() {
    let (mut session, owner) = session(WEAVE_ID);
    edit(
        &mut session,
        owner,
        json!([{"op": "add", "preset": "Effects/Reelcut/Tape stop"}]),
    )
    .unwrap();
    let key = ProcessorKey::from(owner).with_node(NodeId(2));
    let config = session.project().processor(key).unwrap();
    assert_eq!(config.processor.as_str(), "openstudio.stutter");
    assert!(config.state.param(ParamId(0)).is_some());
}

#[test]
fn only_a_weave_holds_a_chain() {
    let (mut session, owner) = session(COMPRESSOR_ID);
    let error = edit(
        &mut session,
        owner,
        json!([{"op": "name", "macro": 1, "name": "A"}]),
    )
    .unwrap_err();
    assert!(error.to_string().contains(WEAVE_SYNTH_ID), "{error}");
}
