use std::borrow::Cow;

use studio_plugin::ParamId;
use studio_plugin::layout::{Control, Display, GraphStyle, Item, MeterSet, Section, Widget};

use super::*;

fn control(widget: Widget, label: &'static str) -> Item {
    Item::Control(Control {
        param: ParamId(0),
        label: Cow::Borrowed(label),
        widget,
        unit: "",
        choice_chars: 12,
    })
}

fn section(rows: Vec<Vec<Item>>) -> Section {
    Section {
        title: Cow::Borrowed("Filter"),
        enable: None,
        rows,
    }
}

fn flat(_: studio_plugin::layout::ValueOf<'_>) -> studio_plugin::layout::CurvePoints {
    Vec::new()
}

#[test]
fn control_rows_share_the_widest_rows_columns() {
    let section = section(vec![
        vec![control(Widget::Choice, "Type")],
        vec![
            control(Widget::Knob, "Cutoff"),
            control(Widget::Knob, "Res"),
        ],
        vec![control(Widget::Knob, "Drive")],
    ]);
    assert_eq!(columns(&section), 2);
    let size = section_size(&section);
    assert!(!size.grows);
    assert!(size.min >= grid_width(2, CELL_MIN_WIDTH));
    assert!(size.natural >= grid_width(2, CELL_WIDTH));
}

#[test]
fn a_picture_makes_a_section_grow_from_its_narrowest() {
    let section = section(vec![
        vec![Item::Display(Display::Curve(flat))],
        vec![control(Widget::Knob, "Cutoff")],
    ]);
    let size = section_size(&section);
    assert!(size.grows);
    assert!(size.natural > size.min);
    assert!(size.min >= DISPLAY_MIN_WIDTH);
}

#[test]
fn square_graphs_and_meters_keep_their_width() {
    let transfer = display_size(&Display::Graph {
        draw: flat,
        style: GraphStyle::Transfer,
    });
    assert!(!transfer.grows);
    let meters = display_size(&Display::Meters(MeterSet::DYNAMICS));
    assert_eq!(meters.min, meters.natural);
    assert_eq!(meters.min, meter_width(MeterSet::DYNAMICS));
}

#[test]
fn a_lone_fader_is_small_enough_to_stack() {
    let size = section_size(&section(vec![vec![control(Widget::Slider, "Level")]]));
    assert!(size.natural <= SIDE_MAX);
    assert!(size.height > SLIDER_HEIGHT);
}

#[test]
fn a_row_shares_its_band_and_name_lines() {
    let short = [
        control(Widget::Choice, "Type"),
        control(Widget::Slider, "Level"),
        control(Widget::Knob, "Drive"),
    ];
    let lines = RowLines::of(&short, CELL_WIDTH);
    assert_eq!(lines.band, SLIDER_HEIGHT);
    assert_eq!(lines.names, 1);
    let long = [
        control(Widget::Knob, "Drive"),
        control(Widget::Knob, "Velocity brightness"),
    ];
    assert_eq!(RowLines::of(&long, CELL_WIDTH).names, NAME_LINES);
    // Wide letters wrap this at 68 pixels in the app's font.
    let close = [control(Widget::Knob, "Low damping")];
    assert_eq!(RowLines::of(&close, CELL_WIDTH).names, NAME_LINES);
}

mod builtins {
    use studio_plugin::ProcessorState;
    use studio_plugin::builtin::{editor_layout, factories};
    use studio_plugin::layout::{LayoutWidth, PackRules, PackedRow, pack};

    use super::super::super::layout_view::dialog_width;
    use studio_plugin::layout::BoxSize;

    use super::*;

    /// Prints every packed page when set, to review layouts without a
    /// screen.
    const PRINT_ENV: &str = "FEATHERDAW_PRINT_PLANS";

    fn rules(width: LayoutWidth) -> PackRules {
        PackRules {
            width: dialog_width(width) - 2.0 * DIALOG_INSET,
            gap: GAP,
            side_max: SIDE_MAX,
            stack_slack: STACK_SLACK,
            squeeze: SQUEEZE,
        }
    }

    fn describe(row: &PackedRow, titles: &[String], sizes: &[BoxSize]) -> String {
        row.columns
            .iter()
            .map(|column| {
                let names: Vec<String> = column
                    .sections
                    .iter()
                    .map(|place| {
                        let size = sizes[place.section];
                        format!(
                            "{}[{:.0}-{:.0}]",
                            titles[place.section], size.min, size.natural
                        )
                    })
                    .collect();
                format!("{}({:.0})", names.join("/"), column.width)
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }

    #[test]
    fn every_builtin_page_fills_its_rows_and_never_leaves_a_lone_small_box() {
        let print = std::env::var_os(PRINT_ENV).is_some();
        for factory in factories() {
            let id = factory.info().id.clone();
            let Ok(instance) = factory.create(&ProcessorState::default()) else {
                continue;
            };
            let layout = editor_layout(id.as_str(), instance.controller.params());
            let rules = rules(layout.width);
            for tab in &layout.tabs {
                let sizes: Vec<_> = tab.sections.iter().map(section_size).collect();
                let titles: Vec<String> =
                    tab.sections.iter().map(|s| s.title.to_string()).collect();
                let rows = pack(&sizes, rules);
                for (index, row) in rows.iter().enumerate() {
                    if print {
                        println!(
                            "{id} [{}] {:.0}: {}",
                            tab.title,
                            row.height,
                            describe(row, &titles, &sizes)
                        );
                    }
                    let widths: f32 = row.columns.iter().map(|column| column.width).sum::<f32>()
                        + rules.gap * row.columns.len().saturating_sub(1) as f32;
                    assert!(
                        (widths - rules.width).abs() < 0.5,
                        "{id} {}: row {index} is {widths} wide",
                        tab.title
                    );
                    let lone_small = index > 0
                        && row.columns.len() == 1
                        && row.columns[0]
                            .sections
                            .iter()
                            .all(|place| sizes[place.section].natural <= SIDE_MAX);
                    if print && lone_small {
                        println!("LONE {id} {}", tab.title);
                    } else {
                        assert!(
                            !lone_small,
                            "{id} {}: row {index} is a lone small box",
                            tab.title
                        );
                    }
                }
            }
        }
    }
}

/// `label` broken at spaces into lines of at most `chars`, as the editor
/// wraps a name, or `None` if a word alone is too long and would break.
fn wrap(label: &str, chars: usize) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    for word in label.split_whitespace() {
        if word.chars().count() > chars {
            return None;
        }
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= chars => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    Some(lines)
}

#[test]
fn wrapping_breaks_only_between_words() {
    assert_eq!(
        wrap("Unison Detune ¢", 11),
        Some(vec!["Unison".into(), "Detune ¢".into()])
    );
    assert_eq!(wrap("Downsample", 9), None);
}

#[test]
fn every_built_in_name_fits_its_cell_without_breaking_a_word() {
    use studio_plugin::ProcessorState;
    let chars = (CELL_WIDTH / CHAR_WIDTH) as usize;
    let mut bad = Vec::new();
    for factory in studio_plugin::builtin::factories() {
        let id = factory.info().id.clone();
        let instance = factory
            .create(&ProcessorState::default())
            .expect("built-ins build");
        let layout =
            studio_plugin::builtin::editor_layout(id.as_str(), instance.controller.params());
        let controls = layout
            .tabs
            .iter()
            .flat_map(|tab| &tab.sections)
            .flat_map(|section| section.rows.iter().flatten())
            .filter_map(|item| match item {
                Item::Control(control) => Some(control),
                Item::Display(_) => None,
            });
        for control in controls {
            let fits = match control.widget {
                Widget::Knob | Widget::Slider | Widget::Lcd => {
                    wrap(&control.label, chars).is_some_and(|lines| lines.len() <= NAME_LINES)
                }
                Widget::Choice | Widget::Toggle => true,
            };
            if !fits {
                bad.push(format!("{id}: {}", control.label));
            }
        }
    }
    assert!(bad.is_empty(), "names that break or clip: {bad:#?}");
}
