//! The pitch shifter's editor: a note's harmonics before (short stems) and
//! after (tall stems) the shift, the meters, then the controls.

use super::config::{
    CENTS_PER_SEMITONE, FINE, FORMANT, KEEP_FORMANTS, PICTURE_FORMANT_HZ, PICTURE_FORMANT_OCTAVES,
    PICTURE_HARMONICS, PICTURE_ROOT_HZ, PICTURE_SHIFTED_HEIGHT, PICTURE_SOURCE_HEIGHT, PITCH,
    SEMITONES_PER_OCTAVE,
};
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, param, response,
    response_x,
};

/// Semitones as a frequency ratio.
fn ratio(semitones: f64) -> f64 {
    (semitones / SEMITONES_PER_OCTAVE).exp2()
}

/// The source's spectral envelope: one broad formant peak.
fn envelope(hz: f64) -> f64 {
    let octaves = (hz / PICTURE_FORMANT_HZ).log2() / PICTURE_FORMANT_OCTAVES;
    (-octaves * octaves).exp()
}

/// Harmonics of a low note as stems on a log frequency axis. Shifted, they
/// keep the source's envelope when formants are kept (moved by Formant),
/// or carry it along with the pitch otherwise.
fn shift_picture(value: ValueOf<'_>) -> CurvePoints {
    let pitch = ratio(read(value, PITCH) + read(value, FINE) / CENTS_PER_SEMITONE);
    let keep = read(value, KEEP_FORMANTS) >= 0.5;
    let formant = if keep {
        ratio(read(value, FORMANT))
    } else {
        pitch
    };
    let mut stems: Vec<(f64, f64)> = (1..=PICTURE_HARMONICS)
        .flat_map(|harmonic| {
            let source = PICTURE_ROOT_HZ * harmonic as f64;
            let shifted = source * pitch;
            [
                (source, PICTURE_SOURCE_HEIGHT * envelope(source)),
                (
                    shifted,
                    PICTURE_SHIFTED_HEIGHT * envelope(shifted / formant),
                ),
            ]
        })
        .collect();
    stems.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut points = vec![[0.0, 0.0]];
    for (hz, height) in stems {
        let x = response_x(hz) as f32;
        points.extend([[x, 0.0], [x, height as f32], [x, 0.0]]);
    }
    points.push([1.0, 0.0]);
    points
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Harmonics").row([response(shift_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Pitch").row([
                param("Pitch"),
                param("Fine").unit(" ct"),
                param("Window"),
            ]),
            SectionSpec::new("Formant")
                .enable("Keep formants")
                .params(["Formant"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
