//! Every built-in editor layout places every parameter once.

use std::collections::HashSet;

use crate::ProcessorKind;
use crate::layout::{Display, Item, LayoutIssue, envelope_curve, resolve};
use crate::param::ParamId;
use crate::state::ProcessorState;

#[test]
fn hand_written_layouts_resolve_without_issues() {
    let mut written = 0;
    for factory in super::factories() {
        let id = factory.info().id.clone();
        let Some(spec) = super::layout_spec(id.as_str()) else {
            continue;
        };
        written += 1;
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params = instance.controller.params();
        let (layout, issues) = resolve(&spec, params);
        assert_eq!(issues, Vec::<LayoutIssue>::new(), "{id}");
        let placed: Vec<ParamId> = layout.params().collect();
        let unique: HashSet<ParamId> = placed.iter().copied().collect();
        assert_eq!(placed.len(), params.len(), "{id}");
        assert_eq!(unique.len(), params.len(), "{id}");
        let again: Vec<ParamId> = resolve(&spec, params).0.params().collect();
        assert_eq!(placed, again, "{id}");
    }
    assert_eq!(written, 68);
}

#[test]
fn every_builtin_gets_a_complete_layout() {
    for factory in super::factories() {
        let id = factory.info().id.clone();
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params = instance.controller.params();
        let layout = super::editor_layout(id.as_str(), params);
        let placed: HashSet<ParamId> = layout.params().collect();
        let all: HashSet<ParamId> = params.iter().map(|param| param.id).collect();
        assert_eq!(placed, all, "{id}");
        assert!(!layout.tabs.is_empty(), "{id}");
    }
}

#[test]
fn shift_curves_follow_the_default_shapes() {
    let factory = super::factories()
        .into_iter()
        .find(|factory| factory.info().id.as_str() == super::SHIFT_ID)
        .expect("shift is registered");
    let instance = factory
        .create(&ProcessorState::default())
        .expect("shift builds");
    let params = instance.controller.params().to_vec();
    let value = |id: ParamId| {
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let layout = super::editor_layout(super::SHIFT_ID, &params);
    let curves: Vec<_> = layout.tabs[0]
        .sections
        .iter()
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(Display::Curve(draw)) => Some(draw(&value)),
            _ => None,
        })
        .collect();
    assert_eq!(curves.len(), 2);
    for points in &curves {
        assert!(points.len() > 2);
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    // The neutral volume shape is full volume all the way.
    assert!(curves[1].iter().all(|[_, y]| (*y - 1.0).abs() < 1e-3));
}

#[test]
fn every_instrument_has_a_hand_written_layout_with_a_picture() {
    for factory in super::factories() {
        let info = factory.info();
        // A chain draws its graph, and its macros are named by the user.
        if info.kind != ProcessorKind::Instrument || super::is_chain_host(&info.id) {
            continue;
        }
        let id = info.id.as_str();
        let spec = super::layout_spec(id);
        assert!(spec.is_some(), "{id} has no layout");
        let Some(spec) = spec else {
            continue;
        };
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let layout = resolve(&spec, instance.controller.params()).0;
        let pictures = layout
            .tabs
            .iter()
            .flat_map(|tab| &tab.sections)
            .flat_map(|section| section.rows.iter().flatten())
            .filter(|item| matches!(item, Item::Display(_)))
            .count();
        assert!(pictures > 0, "{id} draws nothing");
        for tab in &layout.tabs {
            for section in &tab.sections {
                assert!(!section.title.is_empty(), "{id}");
            }
        }
    }
}

#[test]
fn instrument_pictures_stay_in_range_at_defaults_and_extremes() {
    for factory in super::factories() {
        let info = factory.info();
        if info.kind != ProcessorKind::Instrument {
            continue;
        }
        let id = info.id.as_str();
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params = instance.controller.params().to_vec();
        let layout = super::editor_layout(id, &params);
        let pick = |id: ParamId, at: fn(&crate::ParamDescriptor) -> f64| {
            params.iter().find(|param| param.id == id).map_or(0.0, at)
        };
        let settings: [fn(&crate::ParamDescriptor) -> f64; 3] =
            [|param| param.default, |param| param.min, |param| param.max];
        for at in settings {
            let value = |id: ParamId| pick(id, at);
            for item in layout
                .tabs
                .iter()
                .flat_map(|tab| &tab.sections)
                .flat_map(|section| section.rows.iter().flatten())
            {
                let Item::Display(display) = item else {
                    continue;
                };
                let in_unit = |points: &[[f32; 2]]| {
                    points.len() >= 2
                        && points
                            .iter()
                            .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
                };
                match display.clone() {
                    Display::Envelope {
                        attack,
                        decay,
                        sustain,
                        release,
                    } => {
                        let points = envelope_curve(
                            value(attack),
                            value(decay),
                            value(sustain),
                            value(release),
                        );
                        assert!(in_unit(&points), "{id} envelope");
                    }
                    Display::Curve(draw)
                    | Display::Points { draw, .. }
                    | Display::Analyzer(draw)
                    | Display::Crossovers { draw, .. }
                    | Display::Wave(draw)
                    | Display::Graph { draw, .. } => {
                        assert!(in_unit(&draw(&value)), "{id} curve");
                    }
                    Display::Editable(curve) => {
                        assert!(in_unit(&(curve.read)(&[], &value)), "{id} editable curve");
                    }
                    Display::Frames { draw, .. } => {
                        let stack = draw(&value, None);
                        assert!(!stack.frames.is_empty(), "{id} frames");
                        assert!((0.0..=1.0).contains(&stack.position), "{id} position");
                        assert!(
                            stack
                                .frames
                                .iter()
                                .chain([&stack.current])
                                .all(|cycle| cycle.len() >= 2
                                    && cycle.iter().all(|sample| sample.is_finite())),
                            "{id} frames"
                        );
                    }
                    Display::Meters(_) | Display::GainMeters(_) => {}
                    Display::Steps(draw) => {
                        let steps = draw(&value);
                        assert!(!steps.is_empty(), "{id} steps");
                        assert!(
                            steps.iter().all(|step| (0.0..=1.0).contains(&step.level)),
                            "{id} steps"
                        );
                    }
                    Display::Keys(draw) => {
                        let map = draw(&value);
                        assert!(map.low <= map.high, "{id} keys");
                        assert!(
                            map.marks
                                .iter()
                                .all(|key| (map.low..=map.high).contains(key)),
                            "{id} key marks"
                        );
                    }
                    Display::Sample(draw) => {
                        let marks = draw(&value);
                        assert!(
                            0.0 <= marks.start && marks.start <= marks.end && marks.end <= 1.0,
                            "{id} sample"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn step_bass_strip_follows_the_pattern_length() {
    let factory = super::factories()
        .into_iter()
        .find(|factory| factory.info().id.as_str() == super::STEPBASS_ID)
        .expect("step bass is registered");
    let instance = factory
        .create(&ProcessorState::default())
        .expect("step bass builds");
    let params = instance.controller.params().to_vec();
    let length = params
        .iter()
        .find(|param| param.name == "Length")
        .expect("length")
        .id;
    let value = |id: ParamId| {
        if id == length {
            return 8.0;
        }
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let layout = super::editor_layout(super::STEPBASS_ID, &params);
    let steps = layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .find_map(|item| match item {
            Item::Display(Display::Steps(draw)) => Some(draw(&value)),
            _ => None,
        })
        .expect("a step strip");
    assert_eq!(steps.len(), 16);
    assert_eq!(steps.iter().filter(|step| step.active).count(), 8);
}

#[test]
fn sample_players_report_an_overview_for_their_editor() {
    for id in [super::SAMPLER_ID, super::GRAIN_ID] {
        let factory = super::factories()
            .into_iter()
            .find(|factory| factory.info().id.as_str() == id)
            .expect("registered");
        let instance = factory
            .create(&ProcessorState::default())
            .expect("builds with the bundled sample");
        let overview = instance.controller.sample_overview().expect(id);
        assert!(!overview.is_empty(), "{id}");
        assert!(
            overview.iter().all(|peak| (0.0..=1.0).contains(peak)),
            "{id}"
        );
        assert!(overview.iter().any(|peak| *peak > 0.0), "{id} is silent");
    }
}

/// Effects whose editors another change owns.
const OTHER_EDITORS: [&str; 2] = [super::PITCH_CORRECTOR_ID, super::TUNER_ID];

fn displays(layout: &crate::layout::ParamLayout) -> Vec<Display> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(display) => Some(display.clone()),
            Item::Control(_) => None,
        })
        .collect()
}

#[test]
fn every_effect_has_a_picture_or_live_display() {
    use crate::registry::ProcessorKind;
    for factory in super::factories() {
        let info = factory.info();
        let id = info.id.as_str();
        if info.kind != ProcessorKind::Effect
            || OTHER_EDITORS.contains(&id)
            || super::is_chain_host(&info.id)
        {
            continue;
        }
        let spec = super::layout_spec(id);
        assert!(spec.is_some(), "{id} has no layout");
        let Some(spec) = spec else { continue };
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let (layout, _) = resolve(&spec, instance.controller.params());
        let shown = displays(&layout);
        // The visualizers draw their own live display above the layout.
        let visual = instance.controller.visual_tap().is_some();
        // Slackline's editor draws the playing curves from its readout, and
        // Descant's shows its pitch lanes.
        let live = matches!(
            instance.controller.readout(),
            Some(crate::registry::Readout::Slots(_) | crate::registry::Readout::Harmony(_))
        );
        assert!(visual || live || !shown.is_empty(), "{id} shows no picture");
        let wants_meters = shown.iter().any(|d| matches!(d, Display::Meters(_)));
        assert_eq!(
            wants_meters,
            instance.controller.meters().is_some(),
            "{id}: meters on screen and in the controller disagree"
        );
    }
}

#[test]
fn effect_pictures_stay_in_the_unit_square_at_the_extremes() {
    use crate::param::ParamDescriptor;
    for factory in super::factories() {
        let id = factory.info().id.clone();
        let Some(spec) = super::layout_spec(id.as_str()) else {
            continue;
        };
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let params: Vec<ParamDescriptor> = instance.controller.params().to_vec();
        let (layout, _) = resolve(&spec, &params);
        let pick: [fn(&ParamDescriptor) -> f64; 3] = [|p| p.default, |p| p.min, |p| p.max];
        for choose in pick {
            let value = |param: ParamId| params.iter().find(|p| p.id == param).map_or(0.0, choose);
            for display in displays(&layout) {
                let draw = match display {
                    Display::Curve(draw) | Display::Analyzer(draw) | Display::Wave(draw) => draw,
                    Display::Graph { draw, .. }
                    | Display::Points { draw, .. }
                    | Display::Crossovers { draw, .. } => draw,
                    Display::Editable(curve) => {
                        let points = (curve.read)(&[], &value);
                        assert!(points.len() >= 2, "{id}");
                        continue;
                    }
                    Display::Envelope { .. }
                    | Display::Meters(_)
                    | Display::GainMeters(_)
                    | Display::Steps(_)
                    | Display::Keys(_)
                    | Display::Frames { .. }
                    | Display::Sample(_) => continue,
                };
                let points = draw(&value);
                assert!(points.len() >= 2, "{id}");
                assert!(
                    points
                        .iter()
                        .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y)),
                    "{id}: {points:?}"
                );
            }
        }
    }
}

#[test]
fn the_compressor_meters_report_gain_reduction() {
    use crate::processor::{ProcessBlock, ProcessSetup, TransportInfo};
    let factory = super::factories()
        .into_iter()
        .find(|factory| factory.info().id.as_str() == super::COMPRESSOR_ID)
        .expect("compressor is registered");
    let mut instance = factory
        .create(&ProcessorState::default())
        .expect("compressor builds");
    let frames = 512;
    instance.processor.prepare(&ProcessSetup {
        sample_rate: 48_000,
        max_block_frames: frames,
    });
    let loud = vec![0.9_f32; frames];
    let (mut left, mut right) = (vec![0.0_f32; frames], vec![0.0_f32; frames]);
    for _ in 0..20 {
        let mut block = ProcessBlock {
            frames,
            inputs: [&loud, &loud],
            outputs: [&mut left, &mut right],
            events: &[],
            transport: TransportInfo::default(),
            sidechain: None,
        };
        instance.processor.process(&mut block);
    }
    let reading = instance
        .controller
        .meters()
        .expect("the compressor has meters");
    assert!(reading.reduction_db > 6.0, "{reading:?}");
    assert!(reading.input[0] > 0.89, "{reading:?}");
    assert!(reading.output[0] < reading.input[0], "{reading:?}");
    assert!((reading.correlation - 1.0).abs() < 1e-3, "{reading:?}");
}

/// Effects whose in and out meters came after their sound was settled.
const LEVEL_METERED: [&str; 9] = [
    super::DELAY_ID,
    super::ROTARY_ID,
    super::TREMOLO_ID,
    super::STUTTER_ID,
    super::SHIFT_ID,
    super::TAPE_ID,
    super::DUCKER_ID,
    super::GRIT_ID,
    super::SLACKLINE_ID,
];

#[test]
fn level_meters_follow_the_signal_without_allocating() {
    use super::test_support::{Rig, SAMPLE_RATE, peak, sine};
    let factories = super::factories();
    for id in LEVEL_METERED {
        let factory = factories
            .iter()
            .find(|factory| factory.info().id.as_str() == id)
            .expect("the effect is registered");
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        // The rig fails on any allocation while it renders.
        let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
        let input = sine(440.0, 0.5, SAMPLE_RATE as usize / 10);
        let output = rig.run(&input, &input);
        let reading = instance.controller.meters().expect("it has meters");
        for channel in 0..2 {
            let heard = reading.input[channel];
            assert!((0.4..=0.51).contains(&heard), "{id} in: {heard}");
            let loudest = peak(&output[channel]);
            let shown = reading.output[channel];
            assert!(shown > 0.0 && shown <= loudest, "{id} out: {shown}");
        }
    }
}
