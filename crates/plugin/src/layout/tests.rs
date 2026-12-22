use super::*;
use crate::param::{ParamCurve, ParamDescriptor, ParamId, ParamUnit};

fn knob_param(id: u32, name: &'static str) -> ParamDescriptor {
    ParamDescriptor::continuous(
        id,
        name,
        (0.0, 1.0),
        0.5,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )
}

fn controls(layout: &ParamLayout) -> Vec<(String, String)> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| {
            section.rows.iter().flatten().filter_map(|item| match item {
                Item::Control(control) => {
                    Some((section.title.to_string(), control.label.to_string()))
                }
                Item::Display(_) => None,
            })
        })
        .collect()
}

#[test]
fn auto_layout_groups_by_prefix_and_numbered_prefix() {
    let params = vec![
        knob_param(0, "Mix"),
        knob_param(1, "LFO 1 Rate"),
        knob_param(2, "LFO 1 Depth"),
        knob_param(3, "LFO 2 Rate"),
        knob_param(4, "LFO 2 Depth"),
        knob_param(5, "Amp Attack"),
        knob_param(6, "Amp Release"),
        knob_param(7, "Drive Amount"),
    ];
    let (layout, issues) = resolve(&auto_layout(&params), &params);
    assert!(issues.is_empty(), "{issues:?}");
    let found = controls(&layout);
    assert_eq!(found[0], ("General".into(), "Mix".into()));
    assert_eq!(found[1], ("General".into(), "Drive Amount".into()));
    assert!(found.contains(&("LFO 2".into(), "Rate".into())));
    assert!(found.contains(&("Amp".into(), "Release".into())));
    assert_eq!(layout.params().count(), params.len());
}

#[test]
fn resolve_reports_problems_and_keeps_every_param() {
    let params = vec![knob_param(0, "Cutoff"), knob_param(1, "Resonance")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Filter")
                .params(["Cutoff", "Cutoff", "Missing"])
                .row([with_widget("Cutoff", Widget::Toggle)]),
        ],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert!(issues.contains(&LayoutIssue::Duplicate("Cutoff".into())));
    assert!(issues.contains(&LayoutIssue::Unknown("Missing".into())));
    assert!(issues.contains(&LayoutIssue::Unplaced("Resonance".into())));
    let ids: Vec<ParamId> = layout.params().collect();
    assert_eq!(ids, vec![ParamId(0), ParamId(1)]);
    assert_eq!(
        layout.tabs[0].sections.last().map(|s| &*s.title),
        Some("Other")
    );
}

#[test]
fn wrong_widget_falls_back_to_the_kind() {
    let params = vec![knob_param(0, "Mix")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Out").row([with_widget("Mix", Widget::Choice)])],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert_eq!(issues, vec![LayoutIssue::WrongWidget("Mix".into())]);
    let widget = match &layout.tabs[0].sections[0].rows[0][0] {
        Item::Control(control) => Some(control.widget),
        Item::Display(_) => None,
    };
    assert_eq!(widget, Some(Widget::Knob));
}

#[test]
fn prefixes_are_stripped_from_labels() {
    let params = vec![knob_param(0, "Osc A Level"), knob_param(1, "Osc A")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("A")
                .prefix("Osc A ")
                .params(["Osc A Level", "Osc A"]),
        ],
    );
    let (layout, _) = resolve(&spec, &params);
    let labels: Vec<String> = controls(&layout).into_iter().map(|(_, l)| l).collect();
    assert_eq!(labels, vec!["Level".to_owned(), "Osc A".to_owned()]);
}

#[test]
fn envelope_curve_rises_holds_and_falls() {
    let points = envelope_curve(10.0, 200.0, 0.5, 400.0);
    assert_eq!(points.first(), Some(&[0.0, 0.0]));
    let last = points.last().copied().unwrap_or_default();
    assert!((last[0] - 1.0).abs() < 1e-6 && last[1].abs() < 1e-6);
    assert!(points.windows(2).all(|pair| pair[1][0] >= pair[0][0]));
    assert!(points.iter().any(|point| (point[1] - 1.0).abs() < 1e-6));
    assert!(points.iter().all(|point| (0.0..=1.0).contains(&point[1])));
}

#[test]
fn wave_curves_span_one_cycle_around_the_centre() {
    for shape in [
        WaveShape::Sine,
        WaveShape::Triangle,
        WaveShape::Saw,
        WaveShape::Square,
        WaveShape::Pulse(0.25),
        WaveShape::Noise,
    ] {
        let points = wave_curve(shape);
        assert!(points.len() > 2, "{shape:?}");
        assert_eq!(points[0][0], 0.0);
        assert_eq!(points[points.len() - 1][0], 1.0);
        assert!(points.iter().all(|[_, y]| (0.0..=1.0).contains(y)));
    }
    // A sine starts at zero and peaks at a quarter cycle.
    assert!((WaveShape::Sine.at(0.0)).abs() < 1e-9);
    assert!((WaveShape::Triangle.at(0.25) - 1.0).abs() < 1e-9);
    assert!((WaveShape::Triangle.at(0.75) + 1.0).abs() < 1e-9);
}

#[test]
fn filter_curves_pass_and_cut_where_their_type_says() {
    let low = filter_curve(FilterShape::LowPass, 1_000.0, 0.0);
    let high = filter_curve(FilterShape::HighPass, 1_000.0, 0.0);
    let (first, last) = (0, low.len() - 1);
    assert!(low[first][1] > low[last][1]);
    assert!(high[first][1] < high[last][1]);
    let flat = filter_curve(FilterShape::Off, 1_000.0, 1.0);
    assert!(flat.windows(2).all(|pair| pair[0][1] == pair[1][1]));
    // Resonance lifts the peak near the cutoff.
    let peak = |points: &[[f32; 2]]| points.iter().map(|[_, y]| *y).fold(0.0, f32::max);
    assert!(peak(&filter_curve(FilterShape::LowPass, 1_000.0, 1.0)) > peak(&low));
}

#[test]
fn fall_curves_hold_then_fall() {
    let points = fall_curve(1.0, 0.25, 0.5, 1.0);
    assert!((points[0][1] - 1.0).abs() < 1e-6);
    let held = points
        .iter()
        .filter(|[x, _]| *x <= 0.25)
        .all(|[_, y]| (*y - 1.0).abs() < 1e-6);
    assert!(held);
    assert!(points[points.len() - 1][1] < 0.1);
}

#[test]
fn graphs_and_meters_resolve_as_displays() {
    fn line(_: ValueOf<'_>) -> CurvePoints {
        transfer_curve(|level| level)
    }
    let params = vec![knob_param(0, "Mix")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Picture").row([transfer(line), meters(MeterSet::DYNAMICS)]),
            SectionSpec::new("Out").params(["Mix"]),
        ],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert!(issues.is_empty(), "{issues:?}");
    let row = &layout.tabs[0].sections[0].rows[0];
    assert!(matches!(
        row[0],
        Item::Display(Display::Graph {
            style: GraphStyle::Transfer,
            ..
        })
    ));
    assert!(matches!(
        row[1],
        Item::Display(Display::Meters(MeterSet::DYNAMICS))
    ));
    assert!(row.iter().all(|item| match item {
        Item::Display(display) => display.is_live(),
        Item::Control(_) => false,
    }));
}

#[test]
fn graph_helpers_stay_in_the_unit_square() {
    let unity = transfer_curve(|level| level);
    assert!(unity.iter().all(|[x, y]| (x - y).abs() < 1e-6));
    let flat = response_curve(12.0, |_| 0.0);
    assert!(flat.iter().all(|[_, y]| (*y - 0.5).abs() < 1e-6));
    assert!((response_x(response_hz(0.3)) - 0.3).abs() < 1e-9);
    let clip = shape_curve(|x| x * 4.0);
    assert_eq!(clip.first(), Some(&[0.0, 0.0]));
    assert_eq!(clip.last(), Some(&[1.0, 1.0]));
    let stems = tap_points([(0.25, 0.5), (2.0, 3.0)]);
    assert_eq!(
        stems,
        vec![[0.25, 0.0], [0.25, 0.5], [1.0, 0.0], [1.0, 1.0]]
    );
}

#[test]
fn a_unit_in_a_name_is_shortened_in_its_label() {
    let params = [
        knob_param(0, "Unison Detune (cents)"),
        knob_param(1, "Cutoff"),
    ];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Voice").params(["Unison Detune (cents)", "Cutoff"])],
    );
    let (layout, issues) = resolve(&spec, &params);
    assert!(issues.is_empty());
    assert_eq!(
        controls(&layout),
        [
            ("Voice".into(), "Unison detune ¢".into()),
            ("Voice".into(), "Cutoff".into())
        ]
    );
}

fn first_control(spec: &LayoutSpec, params: &[ParamDescriptor]) -> Option<Control> {
    let (layout, _) = resolve(spec, params);
    layout.tabs[0].sections[0]
        .rows
        .iter()
        .flatten()
        .find_map(|item| match item {
            Item::Control(control) => Some(control.clone()),
            Item::Display(_) => None,
        })
}

#[test]
fn labels_are_in_sentence_case_with_acronyms_and_names_kept() {
    let params = [
        knob_param(0, "Low shelf gain"),
        knob_param(1, "Filter Key Track"),
        knob_param(2, "LFO Rate"),
    ];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![
            SectionSpec::new("Low shelf")
                .prefix("Low shelf ")
                .params(["Low shelf gain"]),
            SectionSpec::new("Filter")
                .prefix("Filter ")
                .params(["Filter Key Track", "LFO Rate"]),
        ],
    );
    let (layout, _) = resolve(&spec, &params);
    let labels: Vec<String> = controls(&layout).into_iter().map(|(_, l)| l).collect();
    assert_eq!(labels, ["Gain", "Key track", "LFO rate"]);
}

#[test]
fn a_hosted_plugins_names_keep_their_case() {
    let params = [knob_param(0, "Dry Wet MIX")];
    let control = first_control(&auto_layout(&params), &params);
    assert_eq!(control.map(|c| c.label), Some("Dry Wet MIX".into()));
}

#[test]
fn an_item_can_set_its_label_and_unit() {
    let params = [knob_param(0, "Carrier source")];
    let spec = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Carrier").row([param("Carrier source").label("Source").unit("x")])],
    );
    let control = first_control(&spec, &params).expect("the control resolves");
    assert_eq!((&*control.label, control.unit), ("Source", "x"));
}

#[test]
fn placed_gain_meters_are_found() {
    let with = LayoutSpec::new(LayoutWidth::Narrow).tab(
        "Main",
        vec![SectionSpec::new("Curve").row([gain_meters(1)])],
    );
    let without = LayoutSpec::new(LayoutWidth::Narrow).tab("Main", vec![]);
    assert!(resolve(&with, &[]).0.has_gain_meters());
    assert!(!resolve(&without, &[]).0.has_gain_meters());
}
