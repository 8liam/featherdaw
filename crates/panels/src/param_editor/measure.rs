//! How big each section of a page draws, for the packer. Estimates from the
//! same constants the controls are drawn with; the flex layout absorbs the
//! last few pixels.

use studio_plugin::layout::{BoxSize, Display, GraphStyle, Item, MeterSet, Section, Widget};

use super::config::*;

/// Size of one row entry: narrowest, natural, height and whether it
/// stretches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ItemSize {
    pub min: f32,
    pub natural: f32,
    pub height: f32,
    pub grows: bool,
}

impl ItemSize {
    const fn fixed(width: f32, height: f32) -> Self {
        Self {
            min: width,
            natural: width,
            height,
            grows: false,
        }
    }

    const fn stretch(min: f32, natural: f32, height: f32) -> Self {
        Self {
            min,
            natural,
            height,
            grows: true,
        }
    }
}

/// Grid columns a control takes.
pub(super) fn span(widget: Widget, label: &str) -> u16 {
    let width = match widget {
        Widget::Knob | Widget::Slider | Widget::Lcd => return 1,
        Widget::Choice => CHOICE_WIDTH,
        Widget::Toggle => toggle_width(label),
    };
    (width / (CELL_WIDTH + CONTROL_GAP)).ceil().max(1.0) as u16
}

/// Width of a switch with its name.
fn toggle_width(label: &str) -> f32 {
    LED_SIZE + CONTROL_GAP + label.chars().count() as f32 * CHAR_WIDTH
}

/// Height of a control with its name and value.
fn control_height(widget: Widget) -> f32 {
    match widget {
        Widget::Knob => KNOB_DIAMETER + CELL_TEXT_HEIGHT,
        Widget::Slider => SLIDER_HEIGHT + CELL_TEXT_HEIGHT,
        Widget::Lcd => LCD_HEIGHT + NAME_LINE + CONTROL_GAP,
        Widget::Choice => CHOICE_HEIGHT + NAME_LINE + CONTROL_GAP,
        Widget::Toggle => NAME_LINE,
    }
}

/// Width of a meter strip showing `set`.
pub(super) fn meter_width(set: MeterSet) -> f32 {
    let cells = [set.input, set.reduction, set.output]
        .into_iter()
        .filter(|shown| *shown)
        .count() as f32;
    let stereo = if set.stereo {
        STEREO_BAR_LENGTH + CONTROL_GAP
    } else {
        0.0
    };
    cells * METER_CELL_WIDTH + (cells - 1.0).max(0.0) * CONTROL_GAP + stereo
}

/// Size of a picture.
pub(super) fn display_size(display: &Display) -> ItemSize {
    match display {
        Display::Envelope { .. } | Display::Curve(_) | Display::Points { .. } => {
            ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, DISPLAY_HEIGHT)
        }
        Display::Analyzer(_) | Display::Crossovers { .. } => {
            ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, ANALYZER_HEIGHT)
        }
        Display::Wave(_) => ItemSize::stretch(WAVE_MIN_WIDTH, WAVE_WIDTH, DISPLAY_HEIGHT),
        Display::Steps(_) => ItemSize::stretch(STEPS_MIN_WIDTH, STEPS_WIDTH, STEPS_HEIGHT),
        Display::Keys(_) => ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, KEYS_HEIGHT),
        Display::Sample(_) => ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, SAMPLE_HEIGHT),
        Display::Frames { .. } => {
            ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, FRAMES_HEIGHT)
        }
        Display::Graph { style, .. } => match style {
            GraphStyle::Transfer | GraphStyle::Shape => ItemSize::fixed(GRAPH_SQUARE, GRAPH_SQUARE),
            GraphStyle::Response => {
                ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, GRAPH_HEIGHT)
            }
            GraphStyle::Time | GraphStyle::Taps => {
                ItemSize::stretch(DISPLAY_MIN_WIDTH, DISPLAY_WIDTH, GRAPH_TIME_HEIGHT)
            }
        },
        Display::Meters(set) => ItemSize::fixed(meter_width(*set), METER_STRIP_HEIGHT),
        // The editable curve draws at a fixed size.
        Display::Editable(_) => ItemSize::fixed(DISPLAY_WIDTH, EDITABLE_HEIGHT),
    }
}

/// Whether `display` grows taller to fill its section. Keyboards, step
/// rows, square graphs and meters keep their height.
pub(super) fn fills_height(display: &Display) -> bool {
    match display {
        Display::Envelope { .. }
        | Display::Curve(_)
        | Display::Points { .. }
        | Display::Analyzer(_)
        | Display::Crossovers { .. }
        | Display::Wave(_)
        | Display::Frames { .. }
        | Display::Sample(_) => true,
        Display::Graph { style, .. } => !matches!(style, GraphStyle::Transfer | GraphStyle::Shape),
        Display::Steps(_) | Display::Keys(_) | Display::Meters(_) | Display::Editable(_) => false,
    }
}

/// Whether every entry of `row` is a control, so the row sits on the
/// section's grid.
pub(super) fn is_control_row(row: &[Item]) -> bool {
    row.iter().all(|item| matches!(item, Item::Control(_)))
}

/// Grid columns a section's control rows share: the widest row's spans.
pub(super) fn columns(section: &Section) -> u16 {
    section
        .rows
        .iter()
        .filter(|row| is_control_row(row))
        .map(|row| {
            row.iter()
                .map(|item| match item {
                    Item::Control(control) => span(control.widget, &control.label),
                    Item::Display(_) => 0,
                })
                .sum::<u16>()
        })
        .max()
        .unwrap_or(0)
}

/// Width `columns` grid columns of `cell` pixels need.
pub(super) fn grid_width(columns: u16, cell: f32) -> f32 {
    let count = f32::from(columns);
    count * cell + (count - 1.0).max(0.0) * CONTROL_GAP
}

/// Size of a row that is not on the grid: pictures and controls side by
/// side.
fn free_row(row: &[Item]) -> ItemSize {
    let gaps = CONTROL_GAP * row.len().saturating_sub(1) as f32;
    let sizes = row.iter().map(|item| match item {
        Item::Display(display) => display_size(display),
        Item::Control(control) => ItemSize::fixed(
            f32::from(span(control.widget, &control.label)) * CELL_WIDTH,
            control_height(control.widget),
        ),
    });
    sizes.fold(
        ItemSize {
            min: gaps,
            natural: gaps,
            height: 0.0,
            grows: false,
        },
        |total, size| ItemSize {
            min: total.min + size.min,
            natural: total.natural + size.natural,
            height: total.height.max(size.height),
            grows: total.grows || size.grows,
        },
    )
}

/// Height of a control row.
fn grid_row_height(row: &[Item]) -> f32 {
    row.iter()
        .map(|item| match item {
            Item::Control(control) => control_height(control.widget),
            Item::Display(_) => 0.0,
        })
        .fold(0.0, f32::max)
}

/// Width of a section heading.
fn header_width(section: &Section) -> f32 {
    let led = if section.enable.is_some() {
        LED_SIZE + CONTROL_GAP
    } else {
        0.0
    };
    led + section.title.chars().count() as f32 * CHAR_WIDTH
}

/// How `section` sizes, frame included.
pub(super) fn section_size(section: &Section) -> BoxSize {
    let count = columns(section);
    let header = header_width(section);
    let grid = grid_width(count, CELL_WIDTH);
    let mut min = grid_width(count, CELL_MIN_WIDTH).max(header);
    let mut natural = grid.max(header);
    let mut height = NAME_LINE;
    let mut grows = false;
    for row in &section.rows {
        let size = if is_control_row(row) {
            ItemSize {
                min: grid_width(count, CELL_MIN_WIDTH),
                natural: grid,
                height: grid_row_height(row),
                grows: false,
            }
        } else {
            free_row(row)
        };
        min = min.max(size.min);
        natural = natural.max(size.natural);
        height += CONTROL_GAP + size.height;
        grows |= size.grows;
    }
    let frame = 2.0 * (SECTION_PADDING + SECTION_BORDER);
    BoxSize {
        min: min + frame,
        natural: natural + frame,
        height: height + frame,
        grows,
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
