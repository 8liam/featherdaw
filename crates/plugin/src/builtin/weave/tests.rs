use super::config::*;
use super::{ChainController, chain_of};
use crate::builtin::test_support::*;
use crate::builtin::{COMPRESSOR_ID, SYNTH_ID, TRANSIENT_ID, TREMOLO_ID};
use crate::chain::{CableEnds, Chain, MacroCurve, MacroLink, NodeId, NodeKind, Port};
use crate::param::ParamId;
use crate::preset::{Preset, build_factory_preset, factory_entries};
use crate::processor::{
    EventKind, ExpressionKind, NoteEvent, NoteExpressionEvent, ProcessSetup, TransportInfo,
};
use crate::registry::{Controller, ProcessorInstance, Registry};
use crate::state::{ProcessorConfig, ProcessorId, ProcessorState};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: SAMPLE_RATE,
    max_block_frames: BLOCK,
};
const FRAMES: usize = 4_800;
/// Frames of 10 ms of compressor lookahead.
const LOOKAHEAD: usize = 480;

fn param(processor: &str, name: &str) -> ParamId {
    let config = ProcessorConfig::new(ProcessorId::new(processor));
    crate::preset::builtin_params(&config)
        .and_then(|params| params.into_iter().find(|param| param.name == name))
        .map(|param| param.id)
        .expect("the parameter exists")
}

/// A processor with some parameters set.
fn node(processor: &str, values: &[(&str, f64)]) -> ProcessorConfig {
    let mut config = ProcessorConfig::new(ProcessorId::new(processor));
    for (name, value) in values {
        config.state.set_param(param(processor, name), Some(*value));
    }
    config
}

/// A compressor that never compresses and answers `lookahead` ms late.
fn late(lookahead: f64) -> ProcessorConfig {
    node(
        COMPRESSOR_ID,
        &[("Threshold", 0.0), ("Ratio", 1.0), ("Lookahead", lookahead)],
    )
}

fn state(chain: Chain) -> ProcessorState {
    ProcessorState {
        chain: Some(Box::new(chain)),
        ..ProcessorState::default()
    }
}

fn instance(id: &str, state: &ProcessorState) -> ProcessorInstance {
    let config = ProcessorConfig {
        processor: ProcessorId::new(id),
        state: state.clone(),
        sandbox: None,
    };
    Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("a chain instantiates")
}

fn rig(id: &str, chain: Chain) -> (Rig, Box<dyn Controller>) {
    let made = instance(id, &state(chain));
    (Rig::with_processor(made.processor), made.controller)
}

fn chain_mut(controller: &mut Box<dyn Controller>) -> &mut ChainController {
    controller.chain_mut().expect("a chain controller")
}

fn update(controller: &mut Box<dyn Controller>, chain: &Chain) -> bool {
    chain_mut(controller).update(&Registry::with_builtins(), &state(chain.clone()))
}

fn wire(chain: &mut Chain, cables: &[(NodeId, NodeId, f32)]) {
    for (from, to, gain) in cables {
        chain.connect(CableEnds::audio(*from, *to), *gain).unwrap();
    }
}

/// The dry signal next to a late copy of it.
fn split(lookahead: f64) -> (Chain, NodeId) {
    let mut chain = Chain::through();
    let slow = chain.add_plugin(late(lookahead), [0.0; 2]).unwrap();
    wire(
        &mut chain,
        &[(NodeId::INPUT, slow, 0.0), (slow, NodeId::OUTPUT, 0.0)],
    );
    (chain, slow)
}

fn note_on(key: u8) -> EventKind {
    EventKind::NoteOn(NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        fine_pitch: 0.0,
        glide: Default::default(),
    })
}

/// The one sample above silence, with its value.
fn single_peak(samples: &[f32]) -> (usize, f32) {
    let loud: Vec<(usize, f32)> = samples
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, sample)| sample.abs() > 1.0e-4)
        .collect();
    assert_eq!(loud.len(), 1, "{loud:?}");
    loud[0]
}

#[test]
fn a_new_chain_passes_audio() {
    let mut rig = Rig::new(&super::effect_factory());
    let input = noise(0.5, FRAMES, 3);
    assert_eq!(rig.mono(&input), input);
    assert_eq!(rig.latency(), 0);
}

#[test]
fn a_new_synth_chain_plays_notes() {
    let mut rig = Rig::new(&super::synth_factory());
    let output = rig.mono_events(&vec![0.0; FRAMES], &[(0, note_on(60))]);
    assert!(peak(&output) > 0.01);
}

#[test]
fn parallel_paths_add_up_in_time() {
    let (chain, _) = split(10.0);
    let (mut rig, _) = rig(WEAVE_ID, chain);
    assert_eq!(rig.latency() as usize, LOOKAHEAD);
    let (at, level) = single_peak(&rig.mono(&impulse(100, FRAMES)));
    assert_eq!(at, 100 + LOOKAHEAD);
    assert!((level - 2.0).abs() < 1.0e-3, "{level}");
}

#[test]
fn a_synced_node_follows_the_song_behind_a_late_one() {
    let render = |late_first: bool| {
        let mut chain = Chain::through();
        let mut from = NodeId::INPUT;
        if late_first {
            from = chain.add_plugin(late(10.0), [0.0; 2]).unwrap();
            wire(&mut chain, &[(NodeId::INPUT, from, 0.0)]);
        }
        let pulse = chain
            .add_plugin(node(TREMOLO_ID, &[("Depth", 100.0)]), [0.0; 2])
            .unwrap();
        wire(
            &mut chain,
            &[(from, pulse, 0.0), (pulse, NodeId::OUTPUT, 0.0)],
        );
        chain
            .disconnect(CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT))
            .unwrap();
        let (mut rig, _) = rig(WEAVE_ID, chain);
        rig.transport = TransportInfo {
            playing: true,
            tempo: 120.0,
            position_beats: 1.0,
            beats_per_bar: 4,
        };
        rig.mono(&vec![0.5; FRAMES * 4])
    };
    let (plain, delayed) = (render(false), render(true));
    // The same pulse, `LOOKAHEAD` frames later. The start still smooths.
    for frame in FRAMES..FRAMES * 4 - LOOKAHEAD {
        let (on_time, late) = (plain[frame], delayed[frame + LOOKAHEAD]);
        assert!((on_time - late).abs() < 1.0e-3, "{frame}: {on_time} {late}");
    }
}

#[test]
fn paths_of_different_lengths_meet_at_the_slowest() {
    // Input to a, a to b, a to the output and b to the output, with the dry
    // signal besides: three arrivals at 0, 5 and 15 ms.
    let mut chain = Chain::through();
    let a = chain.add_plugin(late(5.0), [0.0; 2]).unwrap();
    let b = chain.add_plugin(late(10.0), [0.0; 2]).unwrap();
    wire(
        &mut chain,
        &[
            (NodeId::INPUT, a, 0.0),
            (a, b, 0.0),
            (a, NodeId::OUTPUT, 0.0),
            (b, NodeId::OUTPUT, 0.0),
        ],
    );
    let (mut rig, _) = rig(WEAVE_ID, chain);
    let late = LOOKAHEAD * 3 / 2;
    assert_eq!(rig.latency() as usize, late);
    let (at, level) = single_peak(&rig.mono(&impulse(7, FRAMES)));
    assert_eq!(at, 7 + late);
    assert!((level - 3.0).abs() < 1.0e-3, "{level}");
}

#[test]
fn dry_shares_line_up_with_the_late_signal() {
    let (mut chain, slow) = split(10.0);
    chain
        .disconnect(CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT))
        .unwrap();
    chain.set_plugin(slow, Some(0.5), None).unwrap();
    let mut state = state(chain);
    state.set_param(ParamId(MIX), Some(0.5));
    let mut rig = Rig::with_processor(instance(WEAVE_ID, &state).processor);
    let (at, level) = single_peak(&rig.mono(&impulse(50, FRAMES)));
    assert_eq!(at, 50 + LOOKAHEAD);
    assert!((level - 1.0).abs() < 1.0e-3, "{level}");
}

#[test]
fn cable_gain_scales_one_path() {
    let mut chain = Chain::through();
    let ends = CableEnds::audio(NodeId::INPUT, NodeId::OUTPUT);
    let input = noise(0.2, FRAMES, 9);
    for (gain, wanted) in [(-6.0, 0.501), (12.0, 3.981), (-60.0, 0.0)] {
        chain.connect(ends, gain).unwrap();
        let (mut rig, _) = rig(WEAVE_ID, chain.clone());
        let ratio = rms(&rig.mono(&input)) / rms(&input);
        assert!((ratio - wanted).abs() < 0.01, "{gain} dB gave {ratio}");
    }
}

#[test]
fn a_sidechain_cable_keys_its_node_in_time() {
    // The key runs through a late node, so the audio waits for it.
    let mut chain = Chain::empty();
    let key = chain.add_plugin(late(10.0), [0.0; 2]).unwrap();
    let squash = chain
        .add_plugin(
            node(
                COMPRESSOR_ID,
                &[("Threshold", -40.0), ("Ratio", 20.0), ("Sidechain", 1.0)],
            ),
            [0.0; 2],
        )
        .unwrap();
    chain
        .connect(
            CableEnds::new(NodeId::INPUT, Port::Sidechain, key, Port::Audio),
            0.0,
        )
        .unwrap();
    chain
        .connect(
            CableEnds::new(key, Port::Audio, squash, Port::Sidechain),
            0.0,
        )
        .unwrap();
    wire(
        &mut chain,
        &[(NodeId::INPUT, squash, 0.0), (squash, NodeId::OUTPUT, 0.0)],
    );
    let (mut rig, _) = rig(WEAVE_ID, chain);
    assert!(rig.processor.sidechain_input());
    assert_eq!(rig.latency() as usize, LOOKAHEAD);
    let input = sine(440.0, 0.5, FRAMES * 4);
    let quiet = rig.mono_keyed(&input, &vec![0.0; input.len()]);
    let ducked = rig.mono_keyed(&input, &sine(100.0, 0.9, input.len()));
    let tail = FRAMES * 2..;
    assert!(gain_db(&quiet[tail.clone()], &ducked[tail]) < -20.0);
}

/// Links a macro to the gain of a utility node.
fn gain_macro(curve: MacroCurve) -> (Chain, NodeId, ParamId) {
    let mut chain = Chain::empty();
    let gain = chain.add_plugin(node(TRANSIENT_ID, &[]), [0.0; 2]).unwrap();
    wire(
        &mut chain,
        &[(NodeId::INPUT, gain, 0.0), (gain, NodeId::OUTPUT, 0.0)],
    );
    let id = param(TRANSIENT_ID, "Output");
    let list = crate::preset::builtin_params(&node(TRANSIENT_ID, &[])).unwrap();
    let gain_param = list.iter().find(|param| param.id == id).unwrap();
    chain
        .link_macro(MacroLink {
            knob: 2,
            node: gain,
            param: id,
            min: gain_param.to_normalized(-20.0),
            max: gain_param.to_normalized(0.0),
            curve,
        })
        .unwrap();
    (chain, gain, id)
}

#[test]
fn macros_move_inner_parameters_over_their_range() {
    let input = sine(500.0, 0.5, FRAMES * 2);
    let level = |curve, position: f64, live: bool| {
        let (chain, ..) = gain_macro(curve);
        let mut state = state(chain);
        if !live {
            state.set_param(ParamId(2), Some(position));
        }
        let mut rig = Rig::with_processor(instance(WEAVE_ID, &state).processor);
        let value = EventKind::Param {
            id: ParamId(2),
            value: position,
        };
        let events = [(0, value)];
        let output = rig.mono_events(&input, if live { &events } else { &[] });
        gain_db(&input[FRAMES..], &output[FRAMES..])
    };
    for live in [false, true] {
        for (curve, position, wanted) in [
            (MacroCurve::Linear, 0.0, -20.0),
            (MacroCurve::Linear, 0.5, -10.0),
            (MacroCurve::Linear, 1.0, 0.0),
            (MacroCurve::SlowStart, 0.5, -15.0),
        ] {
            let got = level(curve, position, live);
            assert!((got - wanted).abs() < 0.2, "{position}: {got} dB");
        }
    }
}

#[test]
fn a_macro_holds_its_parameter_until_it_is_unlinked() {
    let (mut chain, gain, id) = gain_macro(MacroCurve::Linear);
    let input = sine(500.0, 0.5, FRAMES * 2);
    let (mut rig, mut controller) = rig(WEAVE_ID, chain.clone());
    let level = |rig: &mut Rig| {
        let output = rig.mono(&input);
        gain_db(&input[FRAMES..], &output[FRAMES..])
    };
    assert!((level(&mut rig) + 20.0).abs() < 0.2);
    // The stored value and a dragged knob do not reach a held parameter.
    chain_mut(&mut controller).set_node_param(gain, id, 0.0);
    assert!((level(&mut rig) + 20.0).abs() < 0.2);
    chain.unlink_macro(2, gain, id).unwrap();
    assert!(update(&mut controller, &chain));
    assert!(level(&mut rig).abs() < 0.2);
    chain_mut(&mut controller).set_node_param(gain, id, -6.0);
    assert!((level(&mut rig) + 6.0).abs() < 0.2);
}

#[test]
fn a_disabled_node_passes_its_input() {
    let (mut chain, gain, _) = gain_macro(MacroCurve::Linear);
    let input = noise(0.4, FRAMES, 5);
    let (mut rig, mut controller) = rig(WEAVE_ID, chain.clone());
    assert!(rms(&rig.mono(&input)) < rms(&input) * 0.2);
    chain.set_plugin(gain, None, Some(false)).unwrap();
    assert!(update(&mut controller, &chain));
    rig.mono(&input);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn rewiring_keeps_the_sound_of_nodes_that_stay() {
    let mut chain = chain_of(
        &ProcessorId::new(WEAVE_SYNTH_ID),
        &ProcessorState::default(),
    )
    .expect("a synth chain");
    let (mut rig, mut controller) = rig(WEAVE_SYNTH_ID, chain.clone());
    let silence = vec![0.0; FRAMES];
    rig.mono_events(&silence, &[(0, note_on(60))]);
    // An effect joins next to the running synth, which holds its note.
    let synth = chain.processors().next().unwrap().0;
    let slow = chain.add_plugin(late(10.0), [0.0; 2]).unwrap();
    wire(
        &mut chain,
        &[(synth, slow, 0.0), (slow, NodeId::OUTPUT, 0.0)],
    );
    assert!(update(&mut controller, &chain));
    let held = rig.mono(&silence);
    assert!(rms(&held[FRAMES / 2..]) > 0.01);
    assert_eq!(rig.latency() as usize, LOOKAHEAD);
    assert!(rig.processor.take_latency_change());
    assert!(!rig.processor.take_latency_change());
    // Nothing jumps: neighbouring samples stay close through the change.
    let step = held
        .windows(2)
        .fold(0.0_f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
    assert!(step < 0.5, "{step}");
}

#[test]
fn taking_the_note_cable_away_ends_held_notes() {
    let mut chain = chain_of(
        &ProcessorId::new(WEAVE_SYNTH_ID),
        &ProcessorState::default(),
    )
    .expect("a synth chain");
    let (mut rig, mut controller) = rig(WEAVE_SYNTH_ID, chain.clone());
    let silence = vec![0.0; SAMPLE_RATE as usize];
    rig.mono_events(&silence, &[(0, note_on(60))]);
    let synth = chain.processors().next().unwrap().0;
    chain
        .disconnect(CableEnds::notes(NodeId::INPUT, synth))
        .unwrap();
    assert!(update(&mut controller, &chain));
    rig.mono(&silence);
    assert!(peak(&rig.mono(&silence)) < 1.0e-3);
}

#[test]
fn a_keys_node_filters_and_transposes() {
    let mut chain = Chain::empty();
    let keys = chain.free_id();
    let kind = NodeKind::Keys {
        low: 48,
        high: 59,
        transpose: 12,
    };
    chain.insert(keys, kind, [0.0; 2]).unwrap();
    let synth = chain
        .add_plugin(node(SYNTH_ID, &[("Wave", 2.0)]), [0.0; 2])
        .unwrap();
    chain
        .connect(CableEnds::notes(NodeId::INPUT, keys), 0.0)
        .unwrap();
    chain.connect(CableEnds::notes(keys, synth), 0.0).unwrap();
    wire(&mut chain, &[(synth, NodeId::OUTPUT, 0.0)]);
    let silence = vec![0.0; FRAMES * 4];
    let play = |key| {
        let (mut rig, _) = rig(WEAVE_SYNTH_ID, chain.clone());
        rig.mono_events(&silence, &[(0, note_on(key))])
    };
    assert_eq!(peak(&play(47)), 0.0);
    assert_eq!(peak(&play(60)), 0.0);
    // A3 sounds an octave up, at 440 Hz.
    let heard = peak_frequency(&play(57)[FRAMES..], 440.0, 50);
    assert!((heard - 440.0).abs() < 2.0, "{heard}");
}

#[test]
fn a_keys_node_moves_note_expressions_with_their_note() {
    let keys = super::graph::Keys {
        low: 40,
        high: 50,
        transpose: -12,
    };
    let bend = |key| {
        EventKind::NoteExpression(NoteExpressionEvent {
            key,
            channel: 3,
            note_id: None,
            kind: ExpressionKind::Bend,
            value: 1.5,
        })
    };
    assert_eq!(keys.pass(bend(45)), Some(bend(33)));
    assert_eq!(keys.pass(bend(51)), None);
    let wheel = EventKind::PitchBend {
        channel: 0,
        value: 0.5,
    };
    assert_eq!(keys.pass(wheel), Some(wheel));
}

#[test]
fn notes_wait_for_a_late_path_into_the_same_node() {
    // The synth's sidechain is late, so its notes are as well.
    let mut chain = Chain::empty();
    let slow = chain.add_plugin(late(10.0), [0.0; 2]).unwrap();
    let synth = chain.add_plugin(node(SYNTH_ID, &[]), [0.0; 2]).unwrap();
    wire(&mut chain, &[(NodeId::INPUT, slow, 0.0)]);
    chain
        .connect(
            CableEnds::new(slow, Port::Audio, synth, Port::Sidechain),
            0.0,
        )
        .unwrap();
    chain
        .connect(CableEnds::notes(NodeId::INPUT, synth), 0.0)
        .unwrap();
    wire(&mut chain, &[(synth, NodeId::OUTPUT, 0.0)]);
    let (mut rig, _) = rig(WEAVE_SYNTH_ID, chain);
    assert_eq!(rig.latency() as usize, LOOKAHEAD);
    let output = rig.mono_events(&vec![0.0; FRAMES], &[(33, note_on(60))]);
    let start = output.iter().position(|sample| *sample != 0.0).unwrap();
    assert!((33 + LOOKAHEAD..40 + LOOKAHEAD).contains(&start), "{start}");
}

#[test]
fn notes_wired_to_the_output_leave_the_chain() {
    let mut chain = Chain::empty();
    let keys = chain.free_id();
    let kind = NodeKind::Keys {
        low: 0,
        high: 127,
        transpose: 7,
    };
    chain.insert(keys, kind, [0.0; 2]).unwrap();
    chain
        .connect(CableEnds::notes(NodeId::INPUT, keys), 0.0)
        .unwrap();
    chain
        .connect(CableEnds::notes(keys, NodeId::OUTPUT), 0.0)
        .unwrap();
    let (mut rig, _) = rig(WEAVE_SYNTH_ID, chain);
    rig.mono_events(&vec![0.0; BLOCK], &[(5, note_on(60))]);
    let sent = rig.processor.note_output().expect("the chain sends notes");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].offset, 5);
    assert_eq!(sent[0].kind, note_on(67));
    // Without that cable the host forwards what the channel plays itself.
    let plain = Rig::new(&super::synth_factory());
    assert!(plain.processor.note_output().is_none());
}

#[test]
fn a_missing_plugin_passes_audio_and_says_why() {
    let mut chain = Chain::empty();
    let gone = chain
        .add_plugin(
            ProcessorConfig::new(ProcessorId::new("clap:gone")),
            [0.0; 2],
        )
        .unwrap();
    wire(
        &mut chain,
        &[(NodeId::INPUT, gone, 0.0), (gone, NodeId::OUTPUT, 0.0)],
    );
    let (mut rig, mut controller) = rig(WEAVE_ID, chain);
    let input = noise(0.5, FRAMES, 11);
    assert_eq!(rig.mono(&input), input);
    let registry = Registry::with_builtins();
    let controller = chain_mut(&mut controller);
    assert!(controller.node_error(gone).is_some());
    assert!(!controller.needs_update(&registry));
    controller.retry_failed();
    assert!(controller.needs_update(&registry));
}

#[test]
fn a_chain_without_a_running_processor_is_created_again() {
    let (chain, _) = split(0.0);
    let made = instance(WEAVE_ID, &state(chain.clone()));
    let mut controller = made.controller;
    drop(made.processor);
    assert!(!update(&mut controller, &chain));
}

#[test]
fn macro_names_show_in_the_parameter_list() {
    let (mut chain, ..) = gain_macro(MacroCurve::Linear);
    chain.name_macro(2, "Push").unwrap();
    let (_rig, mut controller) = rig(WEAVE_ID, chain.clone());
    let names = |controller: &dyn Controller| -> Vec<String> {
        controller
            .params()
            .iter()
            .map(|param| param.name.to_string())
            .collect()
    };
    let before = names(controller.as_ref());
    assert_eq!(before.len(), 10);
    assert_eq!(&before[1..4], ["Macro 2", "M3 Push", "Macro 4"]);
    chain.name_macro(2, "").unwrap();
    assert!(update(&mut controller, &chain));
    assert_eq!(names(controller.as_ref())[2], "Macro 3");
}

#[test]
fn a_chain_saves_as_a_preset() {
    let (mut chain, gain, _) = gain_macro(MacroCurve::Smooth);
    chain.processor_mut(gain).unwrap().sandbox = Some(true);
    let config = ProcessorConfig {
        processor: ProcessorId::new(WEAVE_ID),
        state: state(chain.clone()),
        sandbox: None,
    };
    let preset = Preset::new("Push", config);
    let back = Preset::from_json(&preset.to_json().unwrap()).unwrap();
    assert_eq!(back, preset);
    let saved = back.config.state.chain.expect("the preset has the chain");
    assert_eq!(saved.links, chain.links);
    // Where a plugin runs is a choice of this machine.
    assert_eq!(saved.processor(gain).unwrap().sandbox, None);
}

#[test]
fn factory_chains_have_named_macros_that_move_something() {
    let mut seen = 0;
    for entry in
        factory_entries().filter(|entry| super::is_chain_host(&ProcessorId::new(entry.processor)))
    {
        seen += 1;
        let preset = build_factory_preset(entry).expect("the preset builds");
        let chain = preset.config.state.chain.expect("a chain");
        assert_eq!(chain.sanitized(), *chain, "{}", entry.name);
        for (knob, name) in chain.macro_names.iter().enumerate() {
            let linked = chain
                .links
                .iter()
                .any(|link| usize::from(link.knob) == knob);
            assert_eq!(!name.is_empty(), linked, "{} macro {knob}", entry.name);
        }
        for (id, _) in chain.processors() {
            assert!(chain.reaches(id, NodeId::OUTPUT), "{} {id:?}", entry.name);
        }
    }
    assert_eq!(seen, 4);
}
