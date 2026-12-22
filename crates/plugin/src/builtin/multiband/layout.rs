//! The multiband dynamics editor: the bands over the live spectrum with a
//! handle at each crossover and the meters, global settings, then one
//! section per band with its curve, the last two bands on a second page.

use super::config::{
    BAND_GAIN, BAND_NAMES, BAND_PARAMS, BAND_STRIDE, BANDS, CROSSOVER_BASE, DEPTH, EXTRA_NAMES,
    EXTRA_PARAMS, INPUT,
};
use super::multiband::{BandParams, band_id};
use crate::builtin::display::{band_split, read};
use crate::builtin::dynamics_kit::MAX_BANDS;
use crate::builtin::effect::DEFAULT_SAMPLE_RATE;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, crossovers, meters,
    transfer, transfer_curve,
};
use crate::param::ParamId;

/// Bands on the first page. The rest go on their own, so no page is taller
/// than a laptop's window.
const MAIN_BANDS: usize = 3;

/// Bands in use: the Bands parameter, within the engine's limits.
fn band_count(value: ValueOf<'_>) -> usize {
    (read(value, BANDS).round() as usize).clamp(1, MAX_BANDS)
}

/// The crossovers between the bands in use.
pub(super) fn splits(value: ValueOf<'_>) -> Vec<ParamId> {
    (1..band_count(value) as u32)
        .map(|split| ParamId(CROSSOVER_BASE + split - 1))
        .collect()
}

/// The active bands' gains between their crossovers.
fn split_picture(value: ValueOf<'_>) -> CurvePoints {
    let crossovers: Vec<f64> = splits(value).into_iter().map(value).collect();
    let gains: Vec<f64> = (0..band_count(value))
        .map(|band| read(value, band_id(band, BAND_GAIN)))
        .collect();
    band_split(&crossovers, &gains)
}

/// Band `B`'s static curve after the input gain: lifted below its upward
/// threshold and compressed or limited above the other, scaled by Depth,
/// then its gain.
fn band_picture<const B: usize>(value: ValueOf<'_>) -> CurvePoints {
    let mut band = BandParams::DEFAULT;
    let extras = BAND_STRIDE..BAND_STRIDE + EXTRA_PARAMS as u32;
    for param in (0..BAND_PARAMS as u32).chain(extras) {
        band.set(param, read(value, band_id(B, param)));
    }
    let settings = band.settings(DEFAULT_SAMPLE_RATE);
    let input = read(value, INPUT);
    let depth = read(value, DEPTH);
    let gain = read(value, band_id(B, BAND_GAIN));
    transfer_curve(|level| {
        let level = level + input;
        if settings.bypass {
            level
        } else {
            level + depth * f64::from(settings.gain_db(level as f32)) + gain
        }
    })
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
    let [knee, upward, up_threshold, solo, bypass] = EXTRA_NAMES[index];
    let prefix = format!("Band {} ", index + 1);
    SectionSpec::new(prefix.trim_end().to_owned())
        .prefix(prefix)
        .row([transfer(BAND_PICTURES[index])])
        .params([threshold, ratio, knee, gain])
        .params([attack, release, upward, up_threshold])
        .params([solo, bypass, limit])
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut sections = vec![
        SectionSpec::new("Bands").row([
            crossovers(split_picture, splits),
            meters(MeterSet::DYNAMICS),
        ]),
        SectionSpec::new("Global").params(["Input", "Output", "Depth", "Mix"]),
        SectionSpec::new("Crossovers").prefix("Crossover ").params([
            "Bands",
            "Crossover 1",
            "Crossover 2",
            "Crossover 3",
            "Crossover 4",
        ]),
        SectionSpec::new("Detector").params(["Lookahead", "Sidechain"]),
        SectionSpec::new("Limiter").params(["Ceiling", "Limiter Release"]),
    ];
    sections.extend((0..MAIN_BANDS).map(band));
    LayoutSpec::new(LayoutWidth::Wide)
        .tab("Main", sections)
        .tab("Bands 4 and 5", (MAIN_BANDS..MAX_BANDS).map(band).collect())
}
