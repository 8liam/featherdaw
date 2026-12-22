//! Tri-Squash's editor: the three bands across the spectrum with the
//! meters, the global controls, then one section per band with its
//! upward and downward curve.

use super::config::{
    BAND_BASE, BAND_GAIN, BAND_NAMES, BAND_STRIDE, BANDS, CROSSOVER_HIGH, CROSSOVER_LOW, DEPTH,
};
use super::trisquash::Band;
use crate::builtin::display::{band_split, read};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, response,
    transfer, transfer_curve,
};

/// Section titles, in band order.
const TITLES: [&str; BANDS] = ["Low", "Mid", "High"];

fn band_id(band: usize, offset: u32) -> u32 {
    BAND_BASE + band as u32 * BAND_STRIDE + offset
}

/// Each band's gain, scaled by Depth like the processor does, between the
/// two crossovers.
fn split_picture(value: ValueOf<'_>) -> CurvePoints {
    let depth = read(value, DEPTH);
    let gains: Vec<f64> = (0..BANDS)
        .map(|band| depth * read(value, band_id(band, BAND_GAIN)))
        .collect();
    band_split(
        &[read(value, CROSSOVER_LOW), read(value, CROSSOVER_HIGH)],
        &gains,
    )
}

/// Band `B`'s static curve: lifted below its up threshold, cut above its
/// down threshold, then its gain, all scaled by Depth.
fn band_picture<const B: usize>(value: ValueOf<'_>) -> CurvePoints {
    let mut band = Band::DEFAULT;
    for offset in 0..BAND_GAIN {
        band.set(offset, read(value, band_id(B, offset)));
    }
    let depth = read(value, DEPTH);
    let gain = read(value, band_id(B, BAND_GAIN));
    transfer_curve(|level| level + depth * (f64::from(band.gain_db(level as f32)) + gain))
}

const BAND_PICTURES: [fn(ValueOf<'_>) -> CurvePoints; BANDS] =
    [band_picture::<0>, band_picture::<1>, band_picture::<2>];

fn band(index: usize) -> SectionSpec {
    let [down_threshold, down_ratio, up_threshold, up_ratio, gain] = BAND_NAMES[index];
    let title = TITLES[index];
    SectionSpec::new(title)
        .prefix(format!("{title} "))
        .row([transfer(BAND_PICTURES[index])])
        .row([
            param(down_threshold),
            param(down_ratio).unit(":1"),
            param(gain),
        ])
        .row([param(up_threshold), param(up_ratio).unit(":1")])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![
        SectionSpec::new("Bands").row([response(split_picture), meters(MeterSet::DYNAMICS)]),
        SectionSpec::new("Crossovers").row([
            param("Low Crossover").label("Low"),
            param("High Crossover").label("High"),
        ]),
        SectionSpec::new("Global").params(["Depth", "Time"]),
    ];
    sections.extend((0..BANDS).map(band));
    sections.push(SectionSpec::new("Output").params(["Input", "Output", "Mix"]));
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
