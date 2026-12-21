use super::pack::*;

const RULES: PackRules = PackRules {
    width: 640.0,
    gap: 8.0,
    side_max: 160.0,
    stack_slack: 0.25,
    squeeze: 0.1,
};

fn picture(min: f32, natural: f32, height: f32) -> BoxSize {
    BoxSize {
        min,
        natural,
        height,
        grows: true,
    }
}

fn controls(width: f32, height: f32) -> BoxSize {
    BoxSize {
        min: width,
        natural: width,
        height,
        grows: false,
    }
}

fn row_width(row: &PackedRow) -> f32 {
    let columns: f32 = row.columns.iter().map(|column| column.width).sum();
    columns + RULES.gap * row.columns.len().saturating_sub(1) as f32
}

fn sections(rows: &[PackedRow]) -> Vec<Vec<Vec<usize>>> {
    rows.iter()
        .map(|row| {
            row.columns
                .iter()
                .map(|column| column.sections.iter().map(|place| place.section).collect())
                .collect()
        })
        .collect()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn every_row_fills_the_page_width() {
    let sizes = [
        picture(180.0, 290.0, 140.0),
        picture(180.0, 290.0, 120.0),
        controls(300.0, 90.0),
        picture(180.0, 290.0, 100.0),
        controls(90.0, 80.0),
    ];
    let rows = pack(&sizes, RULES);
    for row in &rows {
        assert!(close(row_width(row), RULES.width), "{row:?}");
    }
}

#[test]
fn a_lone_row_of_controls_still_fills_the_width() {
    let rows = pack(&[controls(200.0, 80.0), controls(150.0, 90.0)], RULES);
    assert_eq!(rows.len(), 1);
    assert!(close(row_width(&rows[0]), RULES.width));
    // Shared by natural width when nothing has a picture.
    let [left, right] = [&rows[0].columns[0], &rows[0].columns[1]];
    assert!(left.width > right.width);
}

#[test]
fn sections_in_a_row_share_its_height() {
    let sizes = [
        picture(180.0, 290.0, 140.0),
        controls(200.0, 80.0),
        controls(120.0, 60.0),
    ];
    let rows = pack(&sizes, RULES);
    for row in &rows {
        for column in &row.columns {
            let stacked: f32 = column
                .sections
                .iter()
                .map(|place| place.height)
                .sum::<f32>()
                + RULES.gap * column.sections.len().saturating_sub(1) as f32;
            assert!(close(stacked, row.height), "{row:?}");
        }
    }
    assert!(close(rows[0].height, 140.0));
}

#[test]
fn spare_width_goes_to_pictures() {
    let rows = pack(
        &[picture(180.0, 290.0, 120.0), controls(200.0, 80.0)],
        RULES,
    );
    let columns = &rows[0].columns;
    assert!(close(columns[1].width, 200.0));
    assert!(close(columns[0].width, RULES.width - RULES.gap - 200.0));
}

#[test]
fn a_row_a_little_too_wide_squeezes_instead_of_wrapping() {
    let squeezable = BoxSize {
        min: 280.0,
        natural: 340.0,
        height: 80.0,
        grows: false,
    };
    let rows = pack(&[squeezable, squeezable], RULES);
    assert_eq!(rows.len(), 1);
    let columns = &rows[0].columns;
    assert!(close(columns[0].width, columns[1].width));
    assert!(close(row_width(&rows[0]), RULES.width));
    // Far too wide, it wraps.
    let wide = BoxSize {
        min: 280.0,
        natural: 400.0,
        ..squeezable
    };
    assert_eq!(pack(&[wide, wide], RULES).len(), 2);
}

#[test]
fn a_small_last_section_joins_the_row_above_as_a_side_column() {
    // Sampler: sample and keys, then filter and envelope, then a narrow output.
    let sizes = [
        picture(180.0, 290.0, 130.0),
        picture(180.0, 290.0, 130.0),
        picture(180.0, 290.0, 150.0),
        picture(300.0, 300.0, 160.0),
        controls(130.0, 120.0),
    ];
    let rows = pack(&sizes, RULES);
    assert_eq!(
        sections(&rows),
        vec![vec![vec![0], vec![1]], vec![vec![2], vec![3], vec![4]]]
    );
    assert!(close(rows[1].columns[2].width, 130.0));
}

#[test]
fn small_sections_stack_when_the_row_is_full() {
    let sizes = [
        picture(250.0, 290.0, 160.0),
        picture(250.0, 290.0, 160.0),
        controls(100.0, 80.0),
        controls(100.0, 70.0),
    ];
    let rows = pack(&sizes, RULES);
    assert_eq!(sections(&rows), vec![vec![vec![0], vec![1], vec![2, 3]]]);
    let stack = &rows[0].columns[2].sections;
    assert!(close(stack[0].height + stack[1].height + RULES.gap, 160.0));
}

#[test]
fn a_stack_never_grows_far_past_its_row() {
    let sizes = [
        picture(250.0, 290.0, 100.0),
        picture(250.0, 290.0, 100.0),
        controls(100.0, 90.0),
        controls(100.0, 90.0),
        picture(250.0, 290.0, 100.0),
    ];
    let rows = pack(&sizes, RULES);
    assert_eq!(sections(&rows)[0], vec![vec![0], vec![1], vec![2]]);
}

#[test]
fn a_section_wider_than_the_page_gets_its_own_row() {
    let rows = pack(&[controls(100.0, 80.0), picture(700.0, 700.0, 80.0)], RULES);
    assert_eq!(rows.len(), 2);
    assert!(rows[1].columns[0].width <= RULES.width);
}

#[test]
fn nothing_to_pack_packs_nothing() {
    assert!(pack(&[], RULES).is_empty());
}
