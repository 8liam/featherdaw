//! The filter's editor: the response of every slot in use over the live
//! output spectrum, shared controls, then one tab per slot with that
//! slot's own curve.

use super::config::{
    BAND_PASS, DAMPING_MAX, DAMPING_MIN, HIGH_PASS, LOW_PASS, MIX, SLOT_COUNT, SLOT_CUTOFF,
    SLOT_MODE, SLOT_NAMES, SLOT_RESONANCE, SLOTS,
};
use super::filter::slot_id;
use crate::builtin::display::{SvfKind, read, response, svf_db, to_db};
use crate::builtin::dsp::db_to_lin;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, analyzer, meters,
    response as response_graph,
};

/// Mode, cutoff and resonance names of the first slot, the original filter's.
const FIRST_SLOT: [&str; 3] = ["Mode", "Cutoff", "Resonance"];

fn kind(mode: f64) -> SvfKind {
    match mode.round() as u32 {
        LOW_PASS => SvfKind::LowPass,
        HIGH_PASS => SvfKind::HighPass,
        BAND_PASS => SvfKind::BandPass,
        _ => SvfKind::Notch,
    }
}

/// Response of `slot` in dB at `hz`, at its resting cutoff.
fn slot_db(value: ValueOf<'_>, slot: usize, hz: f64) -> f64 {
    let resonance = read(value, slot_id(slot, SLOT_RESONANCE));
    let damping = f64::from(DAMPING_MAX) - resonance * f64::from(DAMPING_MAX - DAMPING_MIN);
    let mode = kind(read(value, slot_id(slot, SLOT_MODE)));
    svf_db(mode, read(value, slot_id(slot, SLOT_CUTOFF)), damping, hz)
}

/// Every slot in use in series, blended with the dry signal by Mix.
fn chain_picture(value: ValueOf<'_>) -> CurvePoints {
    let slots = (read(value, SLOTS).round() as usize).clamp(1, SLOT_COUNT);
    let mix = read(value, MIX);
    response(|hz| {
        let wet_db: f64 = (0..slots).map(|slot| slot_db(value, slot, hz)).sum();
        let wet = f64::from(db_to_lin(wet_db as f32));
        to_db(1.0 - mix + mix * wet)
    })
}

fn slot_picture<const S: usize>(value: ValueOf<'_>) -> CurvePoints {
    response(|hz| slot_db(value, S, hz))
}

const SLOT_PICTURES: [fn(ValueOf<'_>) -> CurvePoints; SLOT_COUNT] = [
    slot_picture::<0>,
    slot_picture::<1>,
    slot_picture::<2>,
    slot_picture::<3>,
];

fn slot_sections(slot: usize) -> Vec<SectionSpec> {
    let names = SLOT_NAMES[slot];
    let prefix = format!("Slot {} ", slot + 1);
    let filter: Vec<&str> = if slot == 0 {
        FIRST_SLOT.to_vec()
    } else {
        names[..3].to_vec()
    };
    vec![
        SectionSpec::new("Filter")
            .prefix(prefix.clone())
            .row([response_graph(SLOT_PICTURES[slot])])
            .params(filter),
        SectionSpec::new("Envelope")
            .prefix(format!("{prefix}env "))
            .params(names[3..6].to_vec()),
        SectionSpec::new("LFO")
            .prefix(format!("{prefix}LFO "))
            .params(names[6..9].to_vec()),
    ]
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    let mut spec = LayoutSpec::new(LayoutWidth::Medium);
    for slot in 0..SLOT_COUNT {
        let mut sections = slot_sections(slot);
        if slot == 0 {
            sections.splice(
                0..0,
                [
                    SectionSpec::new("Response")
                        .row([analyzer(chain_picture), meters(MeterSet::LEVELS)]),
                    SectionSpec::new("Global").params(["Slots", "Drive", "Mix"]),
                ],
            );
        }
        spec = spec.tab(format!("Slot {}", slot + 1), sections);
    }
    spec
}
