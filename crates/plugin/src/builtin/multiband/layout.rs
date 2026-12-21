//! The multiband dynamics editor: the bands across the spectrum with the
//! meters, global settings, then one section per band with its curve.

use super::config::{
    BAND_BASE, BAND_GAIN, BAND_LIMIT, BAND_NAMES, BAND_RATIO, BAND_STRIDE, BAND_THRESHOLD, BANDS,
    CROSSOVER_BASE, INPUT,
};
use crate::builtin::display::{band_split, read, soft_knee};
use crate::builtin::dynamics_kit::{BAND_KNEE_DB, MAX_BANDS};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, response,
    transfer, transfer_curve,
};

fn band_id(band: usize, offset: u32) -> u32 {
    BAND_BASE + band as u32 * BAND_STRIDE + offset
}

/// Bands in use: the Bands parameter, within the engine's limits.
fn band_count(value: ValueOf<'_>) -> usize {
    (read(value, BANDS).round() as usize).clamp(1, MAX_BANDS)
}

/// The active bands' gains between their crossovers.
fn split_picture(value: ValueOf<'_>) -> CurvePoints {
    let count = band_count(value);
    let crossovers: Vec<f64> = (0..count - 1)
        .map(|index| read(value, CROSSOVER_BASE + index as u32))
        .collect();
    let gains: Vec<f64> = (0..count)
        .map(|band| read(value, band_id(band, BAND_GAIN)))
        .collect();
    band_split(&crossovers, &gains)
}

/// Band `B`'s static curve after the input gain: compressed, or limited
/// at its threshold, then its gain.
fn band_picture<const B: usize>(value: ValueOf<'_>) -> CurvePoints {
    let input = read(value, INPUT);
    let threshold = read(value, band_id(B, BAND_THRESHOLD));
    let limit = read(value, band_id(B, BAND_LIMIT)) >= 0.5;
    let ratio = if limit {
        f64::INFINITY
    } else {
        read(value, band_id(B, BAND_RATIO))
    };
    let gain = read(value, band_id(B, BAND_GAIN));
    let knee = f64::from(BAND_KNEE_DB);
    transfer_curve(|level| soft_knee(level + input, threshold, ratio, knee) + gain)
}

const BAND_PICTURES: [fn(ValueOf<'_>) -> CurvePoints; MAX_BANDS] = [
    band_picture::<0>,
    band_picture::<1>,
    band_picture::<2>,
    band_picture::<3>,
    band_picture::<4>,
];

fn band(index: usize) -> SectionSpec {
    let [threshold, ratio, attack, release, gain, limit] = BAND_NAMES[index];
    let prefix = format!("Band {} ", index + 1);
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix)
        .row([transfer(BAND_PICTURES[index])])
        .params([threshold, ratio, gain])
        .params([attack, release, limit])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![
        SectionSpec::new("Bands").row([response(split_picture), meters(MeterSet::DYNAMICS)]),
        SectionSpec::new("Input").params(["Input", "Bands"]),
        SectionSpec::new("Crossovers").prefix("Crossover ").params([
            "Crossover 1",
            "Crossover 2",
            "Crossover 3",
            "Crossover 4",
        ]),
        SectionSpec::new("Limiter").params(["Ceiling", "Limiter Release", "Lookahead"]),
    ];
    sections.extend((0..MAX_BANDS).map(band));
    LayoutSpec::new(LayoutWidth::Wide).tab("Main", sections)
}
