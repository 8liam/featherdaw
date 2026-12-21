//! Packs a page's sections into rows that fill the editor width. Sections in
//! one row share its height, the spare width goes to sections with pictures,
//! and small sections such as an output fader stack into a side column
//! instead of standing alone. Plain geometry: the editor measures the
//! sections and draws what this returns.

/// How one section sizes, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxSize {
    /// The narrowest it can be drawn.
    pub min: f32,
    /// The width it looks best at.
    pub natural: f32,
    /// Its height at its natural width.
    pub height: f32,
    /// It holds a picture that stretches, so it takes spare width first.
    pub grows: bool,
}

impl BoxSize {
    /// Small enough to stack into a side column.
    fn is_small(&self, rules: &PackRules) -> bool {
        !self.grows && self.natural <= rules.side_max
    }
}

/// What a page is packed into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PackRules {
    /// Width of the page.
    pub width: f32,
    /// Gap between sections, across and down.
    pub gap: f32,
    /// Sections no wider than this, without pictures, may stack.
    pub side_max: f32,
    /// How much taller than the rest of its row a stack may grow, as a share
    /// of the row's height.
    pub stack_slack: f32,
    /// How far past the page a row's natural width may run, as a share of
    /// the page, when its sections squeeze in at their narrowest.
    pub squeeze: f32,
}

/// One section's place: which one, and its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Index of the section on the page.
    pub section: usize,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
}

/// A column of a row: one section, or small ones stacked.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Its width.
    pub width: f32,
    /// Sections top to bottom.
    pub sections: Vec<Placement>,
}

/// A row of columns that fills the page width.
#[derive(Debug, Clone, PartialEq)]
pub struct PackedRow {
    /// Height every column of the row is drawn at.
    pub height: f32,
    /// Columns left to right.
    pub columns: Vec<Column>,
}

/// A column while packing.
#[derive(Debug, Clone)]
struct Draft {
    sections: Vec<usize>,
}

impl Draft {
    fn min(&self, sizes: &[BoxSize]) -> f32 {
        self.sections
            .iter()
            .map(|&index| sizes[index].min)
            .fold(0.0, f32::max)
    }

    fn natural(&self, sizes: &[BoxSize]) -> f32 {
        self.sections
            .iter()
            .map(|&index| sizes[index].natural)
            .fold(0.0, f32::max)
    }

    fn height(&self, sizes: &[BoxSize], gap: f32) -> f32 {
        let total: f32 = self.sections.iter().map(|&index| sizes[index].height).sum();
        total + gap * self.sections.len().saturating_sub(1) as f32
    }

    fn grows(&self, sizes: &[BoxSize]) -> bool {
        self.sections.iter().any(|&index| sizes[index].grows)
    }

    fn is_small(&self, sizes: &[BoxSize], rules: &PackRules) -> bool {
        self.sections
            .iter()
            .all(|&index| sizes[index].is_small(rules))
    }
}

/// Width the columns of a row need at their narrowest, gaps included.
fn row_min(row: &[Draft], sizes: &[BoxSize], gap: f32) -> f32 {
    let columns: f32 = row.iter().map(|column| column.min(sizes)).sum();
    columns + gap * row.len().saturating_sub(1) as f32
}

/// Height of the tallest column of `row` other than `skip`.
fn row_height(row: &[Draft], sizes: &[BoxSize], gap: f32, skip: Option<usize>) -> f32 {
    row.iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != skip)
        .map(|(_, column)| column.height(sizes, gap))
        .fold(0.0, f32::max)
}

/// Stacks `section` onto a small column at the end of `row`, if it is small
/// and the stack stays within the row's height and the page's width.
fn try_stack(row: &mut [Draft], section: usize, sizes: &[BoxSize], rules: &PackRules) -> bool {
    if !sizes[section].is_small(rules) {
        return false;
    }
    let Some(last) = row.len().checked_sub(1) else {
        return false;
    };
    if !row[last].is_small(sizes, rules) {
        return false;
    }
    let others = row_height(row, sizes, rules.gap, Some(last));
    let stacked = row[last].height(sizes, rules.gap) + rules.gap + sizes[section].height;
    if others <= 0.0 || stacked > others * (1.0 + rules.stack_slack) {
        return false;
    }
    let widened = sizes[section].min.max(row[last].min(sizes));
    let rest = row_min(&row[..last], sizes, rules.gap);
    let gap = if last == 0 { 0.0 } else { rules.gap };
    if rest + gap + widened > rules.width {
        return false;
    }
    row[last].sections.push(section);
    true
}

/// Width the columns of a row want, gaps included.
fn row_natural(row: &[Draft], sizes: &[BoxSize], gap: f32) -> f32 {
    let columns: f32 = row.iter().map(|column| column.natural(sizes)).sum();
    columns + gap * row.len().saturating_sub(1) as f32
}

/// Breaks the sections into rows at their natural widths. A section may
/// squeeze the row toward its narrowest to fit: a small one always, any
/// other by up to `rules.squeeze`.
fn break_rows(sizes: &[BoxSize], rules: &PackRules) -> Vec<Vec<Draft>> {
    let mut rows: Vec<Vec<Draft>> = Vec::new();
    for (section, size) in sizes.iter().enumerate() {
        let column = Draft {
            sections: vec![section],
        };
        let Some(row) = rows.last_mut() else {
            rows.push(vec![column]);
            continue;
        };
        let natural = row_natural(row, sizes, rules.gap) + rules.gap + size.natural;
        let squeezed = row_min(row, sizes, rules.gap) + rules.gap + size.min;
        let squeezes = squeezed <= rules.width
            && (size.is_small(rules) || natural <= rules.width * (1.0 + rules.squeeze));
        if natural <= rules.width || squeezes {
            row.push(column);
        } else if !try_stack(row, section, sizes, rules) {
            rows.push(vec![column]);
        }
    }
    merge_small_tail(rows, sizes, rules)
}

/// Moves a last row of only small sections into the row above, as one
/// stacked column, when the width allows. A lone output box then sits
/// beside the sections it belongs to.
fn merge_small_tail(
    mut rows: Vec<Vec<Draft>>,
    sizes: &[BoxSize],
    rules: &PackRules,
) -> Vec<Vec<Draft>> {
    if rows.len() < 2 {
        return rows;
    }
    let Some(tail) = rows.last() else {
        return rows;
    };
    if !tail.iter().all(|column| column.is_small(sizes, rules)) {
        return rows;
    }
    let stack = Draft {
        sections: tail
            .iter()
            .flat_map(|column| column.sections.iter().copied())
            .collect(),
    };
    let above = &rows[rows.len() - 2];
    if row_min(above, sizes, rules.gap) + rules.gap + stack.min(sizes) > rules.width {
        return rows;
    }
    rows.pop();
    if let Some(above) = rows.last_mut() {
        above.push(stack);
    }
    rows
}

/// Widths of `row`'s columns. A row wider than the page at natural width
/// squeezes every column the same share of the way to its narrowest; a
/// narrower one gives the spare width, by natural width, to the columns with
/// pictures, or to all when none has one.
fn widths(row: &[Draft], sizes: &[BoxSize], rules: &PackRules) -> Vec<f32> {
    let natural = row_natural(row, sizes, rules.gap);
    if natural > rules.width {
        let min = row_min(row, sizes, rules.gap);
        let share = if natural > min {
            ((rules.width - min) / (natural - min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return row
            .iter()
            .map(|column| {
                let (low, high) = (column.min(sizes), column.natural(sizes));
                (low + (high - low) * share).min(rules.width)
            })
            .collect();
    }
    let spare = rules.width - natural;
    let any_grows = row.iter().any(|column| column.grows(sizes));
    let weight = |column: &Draft| {
        if !any_grows || column.grows(sizes) {
            column.natural(sizes).max(1.0)
        } else {
            0.0
        }
    };
    let total: f32 = row.iter().map(weight).sum();
    row.iter()
        .map(|column| {
            let share = if total > 0.0 {
                spare * weight(column) / total
            } else {
                0.0
            };
            (column.natural(sizes) + share).min(rules.width)
        })
        .collect()
}

/// Packs sections of `sizes`, in order, into rows of `rules.width`.
pub fn pack(sizes: &[BoxSize], rules: PackRules) -> Vec<PackedRow> {
    break_rows(sizes, &rules)
        .into_iter()
        .map(|row| {
            let height = row_height(&row, sizes, rules.gap, None);
            let columns = row
                .iter()
                .zip(widths(&row, sizes, &rules))
                .map(|(column, width)| Column {
                    width,
                    sections: stretch(column, height, sizes, rules.gap, width),
                })
                .collect();
            PackedRow { height, columns }
        })
        .collect()
}

/// The sections of `column` filling `height`: one section takes it all,
/// stacked ones share the spare height evenly.
fn stretch(column: &Draft, height: f32, sizes: &[BoxSize], gap: f32, width: f32) -> Vec<Placement> {
    let count = column.sections.len().max(1) as f32;
    let spare = (height - column.height(sizes, gap)).max(0.0) / count;
    column
        .sections
        .iter()
        .map(|&section| Placement {
            section,
            width,
            height: sizes[section].height + spare,
        })
        .collect()
}
