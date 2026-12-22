//! Descant's parameter list.

use super::config::*;
use crate::builtin::dsp::NOTE_NAMES;
use crate::builtin::effect::{
    db_param, ms_linear_param, number_param, percent_param, stepped_param, toggle_param,
};
use crate::builtin::pitch_corrector::SCALES;
use crate::builtin::pitch_corrector::params::CUSTOM_SCALE;
use crate::config::HARMONY_VOICES;
use crate::param::{ParamCurve, ParamDescriptor, ParamKind, ParamUnit};

pub(super) fn params() -> Vec<ParamDescriptor> {
    // The custom scale has its own note switches, which Descant lacks.
    let scales: Vec<&str> = SCALES[..CUSTOM_SCALE]
        .iter()
        .map(|scale| scale.label)
        .collect();
    let mut params = vec![
        ParamDescriptor::choice(SOURCE, SOURCE_NAME, &SOURCES, SOURCE_DEFAULT),
        ParamDescriptor::choice(KEY, KEY_NAME, &NOTE_NAMES, KEY_DEFAULT),
        ParamDescriptor::choice(SCALE, SCALE_NAME, &scales, SCALE_DEFAULT),
        ParamDescriptor::continuous(
            REFERENCE,
            REFERENCE_NAME,
            REFERENCE_RANGE,
            REFERENCE_DEFAULT,
            ParamUnit::Hertz,
            ParamCurve::Linear,
        ),
        percent_param(
            CORRECTION,
            CORRECTION_NAME,
            CORRECTION_RANGE,
            CORRECTION_DEFAULT,
        ),
        ms_linear_param(GLIDE, GLIDE_NAME, GLIDE_RANGE, GLIDE_DEFAULT),
        db_param(LEAD_LEVEL, LEAD_LEVEL_NAME, LEVEL_RANGE, LEAD_LEVEL_DEFAULT),
        db_param(
            HARMONY_LEVEL,
            HARMONY_LEVEL_NAME,
            LEVEL_RANGE,
            HARMONY_LEVEL_DEFAULT,
        ),
    ];
    params.extend((0..HARMONY_VOICES).flat_map(voice_params));
    params
}

/// The parameters of voice `index`, named "Voice 1 Level" and so on.
fn voice_params(index: usize) -> impl Iterator<Item = ParamDescriptor> {
    let defaults = &VOICE_DEFAULTS[index];
    let base = VOICE_BASE + index as u32 * VOICE_STRIDE;
    let mut semitones = stepped_param(
        SEMITONES,
        SEMITONES_NAME,
        SEMITONES_RANGE,
        defaults.semitones,
    );
    semitones.kind = ParamKind::Stepped {
        unit: ParamUnit::Semitones,
    };
    [
        toggle_param(ON, ON_NAME, defaults.on),
        ParamDescriptor::choice(MODE, MODE_NAME, &MODES, MODE_DEFAULT),
        ParamDescriptor::choice(DEGREE, DEGREE_NAME, &DEGREES, defaults.degree),
        semitones,
        db_param(LEVEL, LEVEL_NAME, LEVEL_RANGE, VOICE_LEVEL_DEFAULT),
        number_param(PAN, PAN_NAME, PAN_RANGE, defaults.pan),
        toggle_param(KEEP_FORMANTS, KEEP_FORMANTS_NAME, KEEP_FORMANTS_DEFAULT),
        ParamDescriptor::continuous(
            FORMANT,
            FORMANT_NAME,
            FORMANT_RANGE,
            FORMANT_DEFAULT,
            ParamUnit::Semitones,
            ParamCurve::Linear,
        ),
        number_param(DETUNE, DETUNE_NAME, DETUNE_RANGE, DETUNE_DEFAULT),
        ms_linear_param(DELAY, DELAY_NAME, DELAY_RANGE, DELAY_DEFAULT),
    ]
    .into_iter()
    .map(move |mut param| {
        param.id.0 += base;
        param.name = format!("{}{}", voice_prefix(index), param.name).into();
        param
    })
}
