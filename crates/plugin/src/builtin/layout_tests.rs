//! Every built-in editor layout places every parameter once.

use std::collections::HashSet;

use crate::layout::{Display, Item, LayoutIssue, resolve};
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
    assert_eq!(written, 49);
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

/// Effects whose editors another change owns.
const OTHER_EDITORS: [&str; 2] = [super::PITCH_CORRECTOR_ID, super::TUNER_ID];

fn displays(layout: &crate::layout::ParamLayout) -> Vec<Display> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(display) => Some(*display),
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
        if info.kind != ProcessorKind::Effect || OTHER_EDITORS.contains(&id) {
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
        assert!(visual || !shown.is_empty(), "{id} shows no picture");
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
                    Display::Curve(draw) | Display::Analyzer(draw) => draw,
                    Display::Graph { draw, .. } => draw,
                    Display::Envelope { .. } | Display::Meters(_) => continue,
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
