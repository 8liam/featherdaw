//! Built-in processors. Each lives in its own folder and is listed once in
//! `factories`.

mod atlas;
mod bellwood;
mod chorus;
mod compressor;
mod convolver;
mod crusher;
mod deesser;
mod delay;
mod descant;
mod display;
mod distortion;
mod doubler;
mod drawbar;
mod drums;
mod dsp;
mod ducker;
mod dustdeck;
mod dynamics_kit;
mod effect;
mod eq;
#[cfg(test)]
mod expression_tests;
mod factory;
mod filament;
mod filter;
#[cfg(test)]
mod fine_pitch_tests;
mod flanger;
mod floorline;
mod fm;
mod formant;
mod gate;
mod grain;
mod grainhaze;
mod grit;
mod hexfm;
#[cfg(test)]
mod hot_loop_tests;
mod instrument;
#[cfg(test)]
mod instrument_tests;
mod kick;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod legacy_tests;
mod limiter;
mod maximizer;
mod metered;
mod multiband;
mod pads;
#[cfg(test)]
mod param_edge_tests;
mod phaser;
mod pitch_corrector;
mod pitch_shifter;
mod plate;
mod prism;
#[cfg(test)]
mod probe;
mod reverb;
mod rider;
mod rotary;
mod sample_kit;
mod sampler;
mod segments;
mod shift;
mod shimmer;
pub mod slackline;
mod slicer;
mod soft_clipper;
mod spring;
mod stack;
mod stepbass;
mod stereo;
mod strand;
mod stutter;
mod synth;
mod tape;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod thump;
mod tideline;
mod tines;
mod transient;
mod tremolo;
mod triosc;
mod trisquash;
mod tuner;
mod undertow;
mod visualizer;
mod vocoder;
mod waveshaper;
mod wavetable;
mod wavetable_file;
mod weave;
mod xenology;

use std::sync::Arc;

use crate::layout::{LayoutSpec, ParamLayout, auto_layout, resolve};
use crate::param::ParamDescriptor;
use crate::registry::ProcessorFactory;

pub use atlas::{
    ATLAS_BUILTIN_PATCHES, ATLAS_ID, ATLAS_LAYERS, ATLAS_PATCH_EXTENSIONS, AtlasPatch, AtlasState,
    check_atlas_patch, sf2_presets, sfz_sample_files,
};
pub use bellwood::BELLWOOD_ID;
pub use chorus::CHORUS_ID;
pub use compressor::COMPRESSOR_ID;
pub use convolver::{
    CONVOLVER_ID, CONVOLVER_IMPULSE_PARAM, IMPULSE_FILE, ImpulseSettings, STRETCH_RANGE,
};
pub use crusher::CRUSHER_ID;
pub use deesser::DEESSER_ID;
pub use delay::DELAY_ID;
pub use descant::DESCANT_ID;
pub use distortion::DISTORTION_ID;
pub use doubler::DOUBLER_ID;
pub use drawbar::DRAWBAR_ID;
pub use drums::{DRUMS_ID, GM_CLAP, GM_CLOSED_HAT, GM_KICK, GM_OPEN_HAT, GM_RIM, GM_SNARE};
pub use dsp::{Pitch, PitchDetector};
pub use ducker::DUCKER_ID;
pub use dustdeck::DUSTDECK_ID;
pub use eq::EQ_ID;
pub use filament::{
    FILAMENT_ID, PICTURE_EXTENSIONS, analyze_resynthesis, check_resynthesis, is_picture,
    resynthesis_file, resynthesis_pending, set_resynthesis,
};
pub use filter::FILTER_ID;
pub use flanger::FLANGER_ID;
pub use floorline::FLOORLINE_ID;
pub use fm::FM_ID;
pub use formant::FORMANT_ID;
pub use gate::GATE_ID;
pub use grain::GRAIN_ID;
pub use grainhaze::GRAINHAZE_ID;
pub use grit::GRIT_ID;
pub use hexfm::HEXFM_ID;
pub use kick::KICK_ID;
pub use limiter::LIMITER_ID;
pub use maximizer::MAXIMIZER_ID;
pub use multiband::MULTIBAND_ID;
pub use pads::{MAX_PAD_LAYERS, PAD_COUNT, PADS_ID, PadError, PadKit, PadSamples, pad_param};
pub use phaser::PHASER_ID;
pub use pitch_corrector::PITCH_CORRECTOR_ID;
pub use pitch_corrector::params as pitch_corrector_params;
pub use pitch_shifter::PITCH_SHIFTER_ID;
pub use plate::PLATE_ID;
pub use prism::PRISM_ID;
pub use prism::preview as prism_preview;
pub use reverb::REVERB_ID;
pub use rider::RIDER_ID;
pub use rotary::ROTARY_ID;
pub use sampler::{SAMPLER_ID, sample_blob, sample_file, sample_name};
pub use shift::SHIFT_ID;
pub use shimmer::SHIMMER_ID;
pub use slackline::SLACKLINE_ID;
pub use slicer::{
    MAX_SLICES, SLICER_BASE_KEY, SLICER_CHOP_MODE, SLICER_ID, SliceKey, SliceSettings, SlicerLoop,
    move_slice_params, set_slice_settings, slice_sources, slicer_base_key,
};
pub use soft_clipper::SOFT_CLIPPER_ID;
pub use spring::SPRING_ID;
pub use stack::STACK_ID;
pub use stepbass::STEPBASS_ID;
pub use stereo::STEREO_ID;
pub use strand::STRAND_ID;
pub use stutter::{
    CurvePoint as StutterPoint, MAX_POINTS as STUTTER_MAX_POINTS, MIN_POINTS as STUTTER_MIN_POINTS,
    PATTERN_COUNT as STUTTER_PATTERNS, STUTTER_ID, StutterPattern, StutterPatterns,
    curve_problem as stutter_curve_problem,
};
pub use synth::SYNTH_ID;
pub use tape::TAPE_ID;
pub use thump::THUMP_ID;
pub use tideline::TIDELINE_ID;
pub use tideline::view as tideline_view;
pub use tines::TINES_ID;
pub use transient::TRANSIENT_ID;
pub use tremolo::TREMOLO_ID;
pub use triosc::TRIOSC_ID;
pub use trisquash::TRISQUASH_ID;
pub use tuner::{TUNER_ID, note_name};
pub use undertow::UNDERTOW_ID;
pub mod visual_params {
    //! Parameter ids and defaults of the Visualizer and Spectrum Analyzer,
    //! for their displays.
    pub use super::visualizer::{
        RANGE, RANGE_DEFAULT, RELEASE, SCOPE_TIME, SCOPE_TIME_DEFAULT, SPEED, SPEED_DEFAULT, TILT,
        TILT_DEFAULT,
    };
}
pub use visualizer::{SPECTRUM_ID, VISUALIZER_ID};
pub use vocoder::VOCODER_ID;
pub use waveshaper::WAVESHAPER_ID;
pub use wavetable::WAVETABLE_ID;
pub use wavetable_file::{
    PrismWavetables, check_wavetable, imports_wavetables, set_wavetable, wavetable_name,
};
pub use weave::{ChainController, WEAVE_ID, WEAVE_SYNTH_ID, chain_of, is_chain_host};
pub use xenology::XENOLOGY_ID;

/// One factory per built-in processor, in menu order.
pub fn factories() -> Vec<Arc<dyn ProcessorFactory>> {
    vec![
        Arc::new(synth::factory()),
        Arc::new(triosc::factory()),
        Arc::new(stack::factory()),
        Arc::new(kick::factory()),
        Arc::new(drums::factory()),
        Arc::new(sampler::factory()),
        Arc::new(slicer::factory()),
        Arc::new(pads::factory()),
        Arc::new(fm::factory()),
        Arc::new(atlas::factory()),
        Arc::new(prism::factory()),
        Arc::new(delay::metered_factory()),
        Arc::new(eq::factory()),
        Arc::new(compressor::metered_factory()),
        Arc::new(limiter::factory()),
        Arc::new(gate::factory()),
        Arc::new(filter::analyzed_factory()),
        Arc::new(distortion::metered_factory()),
        Arc::new(floorline::factory()),
        Arc::new(chorus::metered_factory()),
        Arc::new(flanger::metered_factory()),
        Arc::new(phaser::metered_factory()),
        Arc::new(reverb::metered_factory()),
        Arc::new(convolver::factory()),
        Arc::new(plate::factory()),
        Arc::new(spring::factory()),
        Arc::new(shimmer::factory()),
        Arc::new(waveshaper::factory()),
        Arc::new(crusher::metered_factory()),
        Arc::new(undertow::factory()),
        Arc::new(grainhaze::factory()),
        Arc::new(dustdeck::metered_factory()),
        Arc::new(tape::factory()),
        Arc::new(rotary::factory()),
        Arc::new(tremolo::factory()),
        Arc::new(ducker::factory()),
        Arc::new(vocoder::factory()),
        Arc::new(pitch_shifter::factory()),
        Arc::new(pitch_corrector::factory()),
        Arc::new(formant::factory()),
        Arc::new(deesser::factory()),
        Arc::new(doubler::factory()),
        Arc::new(rider::factory()),
        Arc::new(tuner::factory()),
        Arc::new(stereo::factory()),
        Arc::new(shift::factory()),
        Arc::new(stutter::factory()),
        Arc::new(slackline::factory()),
        Arc::new(multiband::factory()),
        Arc::new(trisquash::factory()),
        Arc::new(maximizer::factory()),
        Arc::new(soft_clipper::factory()),
        Arc::new(grit::factory()),
        Arc::new(transient::factory()),
        Arc::new(visualizer::visualizer_factory()),
        Arc::new(visualizer::spectrum_factory()),
        Arc::new(hexfm::factory()),
        Arc::new(strand::factory()),
        Arc::new(grain::factory()),
        Arc::new(stepbass::factory()),
        Arc::new(thump::factory()),
        Arc::new(xenology::factory()),
        Arc::new(tideline::factory()),
        Arc::new(tines::factory()),
        Arc::new(wavetable::factory()),
        Arc::new(drawbar::factory()),
        Arc::new(bellwood::factory()),
        Arc::new(filament::factory()),
        Arc::new(weave::effect_factory()),
        Arc::new(weave::synth_factory()),
        Arc::new(descant::factory()),
    ]
}

/// The hand-written editor layout of a built-in, by processor id.
pub fn layout_spec(processor: &str) -> Option<LayoutSpec> {
    let spec = match processor {
        SYNTH_ID => synth::layout(),
        KICK_ID => kick::layout(),
        DRUMS_ID => drums::layout(),
        SAMPLER_ID => sampler::layout(),
        TRIOSC_ID => triosc::layout(),
        FM_ID => fm::layout(),
        ATLAS_ID => atlas::layout(),
        PRISM_ID => prism::layout(),
        DELAY_ID => delay::layout(),
        EQ_ID => eq::layout(),
        COMPRESSOR_ID => compressor::layout(),
        REVERB_ID => reverb::layout(),
        SHIFT_ID => shift::layout(),
        STUTTER_ID => stutter::layout(),
        SLACKLINE_ID => slackline::layout(),
        STACK_ID => stack::layout(),
        MULTIBAND_ID => multiband::layout(),
        MAXIMIZER_ID => maximizer::layout(),
        SOFT_CLIPPER_ID => soft_clipper::layout(),
        FLOORLINE_ID => floorline::layout(),
        TRANSIENT_ID => transient::layout(),
        FILTER_ID => filter::layout(),
        STEREO_ID => stereo::layout(),
        SLICER_ID => slicer::layout(),
        PADS_ID => pads::layout(),
        HEXFM_ID => hexfm::layout(),
        STRAND_ID => strand::layout(),
        GRAIN_ID => grain::layout(),
        GRAINHAZE_ID => grainhaze::layout(),
        UNDERTOW_ID => undertow::layout(),
        DUSTDECK_ID => dustdeck::layout(),
        STEPBASS_ID => stepbass::layout(),
        THUMP_ID => thump::layout(),
        TIDELINE_ID => tideline::layout(),
        TINES_ID => tines::layout(),
        DRAWBAR_ID => drawbar::layout(),
        BELLWOOD_ID => bellwood::layout(),
        FILAMENT_ID => filament::layout(),
        XENOLOGY_ID => xenology::layout(),
        WAVETABLE_ID => wavetable::layout(),
        PITCH_SHIFTER_ID => pitch_shifter::layout(),
        PITCH_CORRECTOR_ID => pitch_corrector::layout(),
        FORMANT_ID => formant::layout(),
        TUNER_ID => tuner::layout(),
        DESCANT_ID => descant::layout(),
        CHORUS_ID => chorus::layout(),
        CONVOLVER_ID => convolver::layout(),
        CRUSHER_ID => crusher::layout(),
        DISTORTION_ID => distortion::layout(),
        FLANGER_ID => flanger::layout(),
        GATE_ID => gate::layout(),
        LIMITER_ID => limiter::layout(),
        PHASER_ID => phaser::layout(),
        TRISQUASH_ID => trisquash::layout(),
        VOCODER_ID => vocoder::layout(),
        WAVESHAPER_ID => waveshaper::layout(),
        VISUALIZER_ID => visualizer::visualizer_layout(),
        SPECTRUM_ID => visualizer::spectrum_layout(),
        TAPE_ID => tape::layout(),
        ROTARY_ID => rotary::layout(),
        TREMOLO_ID => tremolo::layout(),
        DUCKER_ID => ducker::layout(),
        GRIT_ID => grit::layout(),
        DEESSER_ID => deesser::layout(),
        DOUBLER_ID => doubler::layout(),
        RIDER_ID => rider::layout(),
        PLATE_ID => plate::layout(),
        SPRING_ID => spring::layout(),
        SHIMMER_ID => shimmer::layout(),
        _ => return None,
    };
    Some(spec)
}

/// The editor layout of any processor: a built-in's own, or parameters
/// grouped by name. Every parameter appears once.
pub fn editor_layout(processor: &str, params: &[ParamDescriptor]) -> ParamLayout {
    let spec = match processor {
        // Its macros are named by the user.
        WEAVE_ID | WEAVE_SYNTH_ID => weave::layout(params),
        _ => layout_spec(processor).unwrap_or_else(|| auto_layout(params)),
    };
    resolve(&spec, params).0
}
