//! The Formant Shifter's editor: the vowel's spectral envelope as the
//! input had it (faint, low) and as it leaves (tall), with the output's
//! harmonics as stems under it, then the meters and the controls.

use super::config::{
    CHARACTER, FORMANT, PICTURE_FLOOR, PICTURE_FORMANTS, PICTURE_HARMONICS, PICTURE_POINTS,
    PICTURE_ROOT_HZ, PICTURE_SOURCE_HEIGHT, PITCH, THROAT,
};
use super::formant::{ratio, shifts, source_hz, tilt};
use crate::builtin::display::read;
use crate::layout::{
    CurvePoints, LayoutSpec, LayoutWidth, MeterSet, SectionSpec, ValueOf, meters, response,
    response_hz, response_x,
};

/// The picture's vowel envelope at `hz`, 0 to 1: a bump in log frequency
/// for each formant over a floor.
fn vowel(hz: f64) -> f64 {
    let bumps = PICTURE_FORMANTS
        .iter()
        .map(|(centre, height, width)| {
            let octaves = (hz.max(1.0) / centre).log2() / width;
            height * (-octaves * octaves).exp()
        })
        .fold(0.0, f64::max);
    bumps.clamp(PICTURE_FLOOR, 1.0)
}

/// The input's envelope drawn faint along the floor, then the moved
/// envelope from right to left with a stem down from it at each shifted
/// harmonic.
fn envelope_picture(value: ValueOf<'_>) -> CurvePoints {
    let (formant, pitch) = shifts(
        read(value, FORMANT),
        read(value, PITCH),
        read(value, CHARACTER),
    );
    let (formant, pitch) = (ratio(formant), ratio(pitch));
    let bend = tilt(read(value, THROAT));
    let moved = |hz: f64| vowel(source_hz(hz, formant, bend));
    let steps = PICTURE_POINTS;
    let mut points: CurvePoints = (0..=steps)
        .map(|step| {
            let x = step as f64 / steps as f64;
            [
                x as f32,
                (PICTURE_SOURCE_HEIGHT * vowel(response_hz(x))) as f32,
            ]
        })
        .collect();
    // Back across the top: the moved envelope, with each harmonic's stem.
    let mut marks: Vec<(f64, bool)> = (0..=steps)
        .map(|step| (1.0 - step as f64 / steps as f64, false))
        .chain(
            (1..=PICTURE_HARMONICS)
                .map(|harmonic| (response_x(PICTURE_ROOT_HZ * pitch * harmonic as f64), true))
                .filter(|(x, _)| *x < 1.0),
        )
        .collect();
    marks.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (x, stem) in marks {
        let height = moved(response_hz(x)) as f32;
        let x = x as f32;
        if stem {
            points.extend([[x, height], [x, 0.0], [x, height]]);
        } else {
            points.push([x, height]);
        }
    }
    points
}

pub(in crate::builtin) fn layout() -> LayoutSpec {
    LayoutSpec::new(LayoutWidth::Medium).tab(
        "Main",
        vec![
            SectionSpec::new("Envelope")
                .row([response(envelope_picture), meters(MeterSet::LEVELS)]),
            SectionSpec::new("Formant").params(["Formant", "Character", "Throat"]),
            SectionSpec::new("Pitch").params(["Pitch", "Mode"]),
            SectionSpec::new("Output").params(["Mix"]),
        ],
    )
}
