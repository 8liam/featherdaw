use super::config::*;
use super::*;
use crate::builtin::{COMPRESSOR_ID, SYNTH_ID, WEAVE_ID};
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};
use crate::state::{ProcessorConfig, ProcessorId, ProcessorState};

fn config(id: &str) -> ProcessorConfig {
    ProcessorConfig::new(ProcessorId::new(id))
}

/// Two compressors in a row between the input and the output.
fn row() -> (Chain, NodeId, NodeId) {
    let mut chain = Chain::empty();
    let first = chain.add_plugin(config(COMPRESSOR_ID), [0.0; 2]).unwrap();
    let second = chain.add_plugin(config(COMPRESSOR_ID), [0.0; 2]).unwrap();
    for (from, to) in [
        (NodeId::INPUT, first),
        (first, second),
        (second, NodeId::OUTPUT),
    ] {
        chain.connect(CableEnds::audio(from, to), 0.0).unwrap();
    }
    (chain, first, second)
}

fn link(node: NodeId, min: f64, max: f64, curve: MacroCurve) -> MacroLink {
    MacroLink {
        knob: 0,
        node,
        param: ParamId(0),
        min,
        max,
        curve,
    }
}

#[test]
fn loops_are_refused_and_leave_the_chain_alone() {
    let (mut chain, first, second) = row();
    let before = chain.clone();
    let loops = [(second, first), (first, first)];
    for (from, to) in loops {
        assert_eq!(
            chain.connect(CableEnds::audio(from, to), 0.0),
            Err(ChainError::Cycle { from, to })
        );
    }
    // A key signal closes a loop as well.
    let key = CableEnds::new(second, Port::Audio, first, Port::Sidechain);
    assert!(matches!(
        chain.connect(key, 0.0),
        Err(ChainError::Cycle { .. })
    ));
    assert_eq!(chain, before);
}

#[test]
fn nodes_run_after_what_feeds_them() {
    let (mut chain, first, second) = row();
    // The last node added feeds the first one.
    let late = chain.add_plugin(config(COMPRESSOR_ID), [0.0; 2]).unwrap();
    chain
        .connect(CableEnds::audio(NodeId::INPUT, late), 0.0)
        .unwrap();
    chain.connect(CableEnds::audio(late, first), 0.0).unwrap();
    assert_eq!(
        chain.order(),
        [NodeId::INPUT, late, first, second, NodeId::OUTPUT]
    );
}

#[test]
fn cables_only_join_matching_ports() {
    let (mut chain, first, _) = row();
    let keys = chain.free_id();
    let kind = NodeKind::Keys {
        low: 0,
        high: 127,
        transpose: 0,
    };
    chain.insert(keys, kind, [0.0; 2]).unwrap();
    for ends in [
        CableEnds::audio(NodeId::INPUT, keys),
        CableEnds::notes(first, keys),
        CableEnds::new(NodeId::INPUT, Port::Notes, first, Port::Audio),
        CableEnds::audio(NodeId::OUTPUT, first),
        CableEnds::audio(first, NodeId::INPUT),
    ] {
        assert!(
            matches!(chain.connect(ends, 0.0), Err(ChainError::BadPorts { .. })),
            "{ends:?}"
        );
    }
    chain
        .connect(CableEnds::notes(NodeId::INPUT, keys), 0.0)
        .unwrap();
    chain.connect(CableEnds::notes(keys, first), 0.0).unwrap();
}

#[test]
fn removing_a_node_takes_its_cables_and_links() {
    let (mut chain, first, second) = row();
    chain
        .link_macro(link(first, 0.0, 1.0, MacroCurve::Linear))
        .unwrap();
    chain.remove(first).unwrap();
    assert!(chain.links.is_empty());
    assert_eq!(chain.cables.len(), 1);
    assert_eq!(chain.cables[0].ends.from, second);
    assert_eq!(chain.remove(NodeId::INPUT), Err(ChainError::FixedNode));
    assert_eq!(chain.remove(first), Err(ChainError::UnknownNode(first)));
    // The freed id is the next one handed out.
    assert_eq!(chain.free_id(), first);
}

#[test]
fn values_outside_their_range_are_refused() {
    let (mut chain, first, _) = row();
    let ends = CableEnds::audio(NodeId::INPUT, first);
    for gain in [CABLE_GAIN_MIN_DB - 1.0, CABLE_GAIN_MAX_DB + 1.0, f32::NAN] {
        assert!(matches!(
            chain.connect(ends, gain),
            Err(ChainError::BadGain(_))
        ));
    }
    assert!(chain.set_plugin(first, Some(1.5), None).is_err());
    assert!(
        chain
            .link_macro(link(first, 0.0, 2.0, MacroCurve::Linear))
            .is_err()
    );
    assert!(chain.name_macro(MACRO_COUNT, "Out").is_err());
    assert_eq!(
        chain
            .add_plugin(config(WEAVE_ID), [0.0; 2])
            .expect_err("a chain in a chain"),
        ChainError::Nested
    );
}

#[test]
fn a_chain_has_room_for_a_fixed_number_of_nodes() {
    let mut chain = Chain::empty();
    for _ in chain.nodes.len()..MAX_CHAIN_NODES {
        chain.add_plugin(config(SYNTH_ID), [0.0; 2]).unwrap();
    }
    assert!(matches!(
        chain.add_plugin(config(SYNTH_ID), [0.0; 2]),
        Err(ChainError::Full { .. })
    ));
}

#[test]
fn a_parameter_has_one_macro_at_most() {
    let (mut chain, first, _) = row();
    chain
        .link_macro(link(first, 0.0, 1.0, MacroCurve::Linear))
        .unwrap();
    let mut other = link(first, 0.2, 0.4, MacroCurve::Smooth);
    other.knob = 3;
    chain.link_macro(other).unwrap();
    assert_eq!(chain.links, [other]);
    assert!(chain.unlink_macro(0, first, ParamId(0)).is_err());
    chain.unlink_macro(3, first, ParamId(0)).unwrap();
    assert!(chain.links.is_empty());
}

#[test]
fn macros_cover_their_range_along_their_curve() {
    let param = ParamDescriptor::continuous(
        0,
        "Level",
        (-10.0, 10.0),
        0.0,
        ParamUnit::Decibels,
        ParamCurve::Linear,
    );
    let node = NodeId(2);
    let at = |min, max, curve, position| link(node, min, max, curve).value(&param, position);
    let close = |value: f64, wanted: f64| {
        assert!((value - wanted).abs() < 1.0e-9, "{value} against {wanted}");
    };
    for curve in [
        MacroCurve::Linear,
        MacroCurve::SlowStart,
        MacroCurve::FastStart,
        MacroCurve::Smooth,
    ] {
        close(at(0.25, 0.75, curve, 0.0), -5.0);
        close(at(0.25, 0.75, curve, 1.0), 5.0);
        // Backwards.
        close(at(1.0, 0.0, curve, 0.0), 10.0);
        close(at(1.0, 0.0, curve, 1.0), -10.0);
    }
    close(at(0.0, 1.0, MacroCurve::Linear, 0.25), -5.0);
    close(at(0.0, 1.0, MacroCurve::SlowStart, 0.5), -5.0);
    close(at(0.0, 1.0, MacroCurve::FastStart, 0.5), 5.0);
    close(at(0.0, 1.0, MacroCurve::Smooth, 0.5), 0.0);
}

#[test]
fn a_broken_file_loads_as_a_sound_chain() {
    let (good, first, second) = row();
    let mut bad = good.clone();
    let mut cable = bad.cables[1];
    cable.ends = CableEnds::audio(second, first);
    bad.cables.push(cable);
    cable.ends = CableEnds::audio(NodeId(40), first);
    bad.cables.push(cable);
    bad.links
        .push(link(NodeId(40), 0.0, 1.0, MacroCurve::Linear));
    let twin = bad.nodes[2].clone();
    bad.nodes.push(twin);
    bad.nodes.push(ChainNode {
        id: NodeId(9),
        at: [f32::NAN, -5.0],
        kind: NodeKind::Plugin {
            config: config(WEAVE_ID),
            enabled: true,
            mix: 1.0,
        },
    });
    bad.nodes.remove(0);
    assert_eq!(bad.sanitized().cables, good.cables);
    assert_eq!(bad.sanitized().nodes, good.nodes);
    assert_eq!(good.sanitized(), good);
}

#[test]
fn chains_survive_json_and_other_states_do_not_mention_them() {
    let (mut chain, first, _) = row();
    chain
        .link_macro(link(first, 0.1, 0.9, MacroCurve::SlowStart))
        .unwrap();
    chain.name_macro(0, "Squash").unwrap();
    let state = ProcessorState {
        chain: Some(Box::new(chain)),
        ..ProcessorState::default()
    };
    let text = serde_json::to_string(&state).unwrap();
    let back: ProcessorState = serde_json::from_str(&text).unwrap();
    assert_eq!(back, state);
    let plain = serde_json::to_string(&ProcessorState::default()).unwrap();
    assert!(!plain.contains("chain"), "{plain}");
    let old: ProcessorState = serde_json::from_str(r#"{"params":[]}"#).unwrap();
    assert_eq!(old.chain, None);
}

#[test]
fn new_nodes_keep_clear_of_cables_and_nodes() {
    let mut chain = Chain::empty();
    let through = CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT);
    chain.connect(through, 0.0).unwrap();
    // The middle is free, but the cable from input to output runs there.
    let below = [MIDDLE_AT[0], MIDDLE_AT[1] + PLACE_STEP[1]];
    assert_eq!(chain.open_place(), below);
    chain.add_plugin(config(COMPRESSOR_ID), below).unwrap();
    let next = chain.open_place();
    assert_eq!(next, [below[0], below[1] + PLACE_STEP[1]]);
    chain.disconnect(through).unwrap();
    assert_eq!(chain.open_place(), MIDDLE_AT);
}
