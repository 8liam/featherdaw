//! The vocoder's editor: the carrier's filter bank across the spectrum over
//! live bars of the input's band levels, the meters, then the carrier, the
//! MIDI notes, the bands, the envelope and the output.

use super::config::{BAND_COUNTS, BANDS, HIGH, LOW, SEMITONES_PER_OCTAVE, SHIFT, WIDTH};
use crate::builtin::display::{SvfKind, read, response, svf_db};
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, analyzer, meters, param,
};

/// Every carrier band, log-spaced from Low to High and moved by the
/// formant shift, each as wide as the band width sets; the loudest band
/// at each frequency is drawn.
fn bands_picture(value: ValueOf<'_>) -> CurvePoints {
    let last = (BAND_COUNTS.len() - 1) as f64;
    let count = BAND_COUNTS[read(value, BANDS).round().clamp(0.0, last) as usize].max(2);
    let (low, high) = (read(value, LOW), read(value, HIGH));
    let ratio = (high / low).powf(1.0 / (count - 1) as f64);
    let width = read(value, WIDTH).max(f64::EPSILON);
    let q = ratio.sqrt() / (ratio - 1.0) / width;
    let shift = (read(value, SHIFT) / SEMITONES_PER_OCTAVE).exp2();
    response(|hz| {
        (0..count)
            .map(|band| {
                let centre = low * ratio.powi(band as i32) * shift;
                svf_db(SvfKind::BandPass, centre, 1.0 / q, hz)
            })
            .fold(f64::NEG_INFINITY, f64::max)
    })
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Wide).tab(
        "Main",
        vec![
            SectionSpec::new("Bands").row([analyzer(bands_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Carrier").row([
                param("Carrier source").label("Source"),
                param("Carrier").label("Wave"),
                param("Pitch (MIDI)").label("Key"),
                param("Chord"),
                param("Detune"),
            ]),
            SectionSpec::new("Notes").params(["Glide", "Note release"]),
            SectionSpec::new("Filter bank").row([
                param("Bands"),
                param("Low band"),
                param("High band"),
                param("Formant shift").unit(" st"),
                param("Band width").unit("x"),
            ]),
            SectionSpec::new("Envelope").params(["Attack", "Release"]),
            SectionSpec::new("Output").params(["Sibilance", "Output", "Mix"]),
        ],
    )
}
