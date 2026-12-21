//! Whole-signal analysis built from the feature functions.

use std::path::Path;

use studio_core::SampleBuffer;

use crate::config::{NATIVE_SAMPLE_RATE, TEMPO_MIN_ONSETS, TEMPO_MIN_SECS};
use crate::error::AnalysisError;
use crate::features::{
    chromagram, classify, duration_secs, envelope_features, estimate_key, estimate_tempo,
    guess_playback, integrated_loudness, integrated_loudness_channels, onset_analysis, peak_dbfs,
    rms_dbfs, root_pitch, spectral_summary,
};
use crate::path_class::class_from_path;
use crate::types::{Analysis, ClassSource, Playback, SampleClass};

/// Decodes `path` at its own sample rate, folds it to mono and analyzes it.
///
/// When the file or a nearby folder name names a class ("snares/", "Open
/// Hat 2.wav"), that class wins over the audio guess; see `class_from_path`.
/// A name that says loop only counts when the audio also plays as a loop.
pub fn analyze_file(path: &Path) -> Result<Analysis, AnalysisError> {
    let buffer = studio_media::decode_file(path, NATIVE_SAMPLE_RATE)?;
    let mut analysis = analyze_buffer(&buffer)?;
    // A "loop" word several folders up ("Loops & One Shots") must not turn a one-shot into a loop.
    let named = class_from_path(path)
        .filter(|class| *class != SampleClass::Loop || analysis.playback == Playback::Loop);
    if let Some(class) = named {
        analysis.class = class;
        analysis.class_source = ClassSource::Path;
    }
    Ok(analysis)
}

/// Analyzes a decoded buffer after averaging its channels to mono. Loudness
/// is measured on the channels themselves, as BS.1770 sums channel power.
pub fn analyze_buffer(buffer: &SampleBuffer) -> Result<Analysis, AnalysisError> {
    let channels = usize::from(buffer.channels.max(1));
    let frames = buffer.frames;
    let mut analysis = analyze_samples(&mono(buffer), buffer.sample_rate)?;
    if channels > 1 {
        let planar: Vec<&[f32]> = buffer
            .data
            .chunks_exact(frames.max(1))
            .take(channels)
            .collect();
        analysis.loudness_lufs = integrated_loudness_channels(&planar, buffer.sample_rate);
    }
    Ok(analysis)
}

/// The channels of `buffer` averaged to mono.
pub(crate) fn mono(buffer: &SampleBuffer) -> Vec<f32> {
    let channels = usize::from(buffer.channels.max(1));
    let frames = buffer.frames;
    (0..frames)
        .map(|frame| {
            let sum: f32 = (0..channels)
                .filter_map(|channel| buffer.data.get(channel * frames + frame))
                .sum();
            sum / channels as f32
        })
        .collect()
}

/// Runs every analysis over mono samples.
pub fn analyze_samples(samples: &[f32], sample_rate: u32) -> Result<Analysis, AnalysisError> {
    if sample_rate == 0 {
        return Err(AnalysisError::InvalidSampleRate);
    }
    if samples.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let duration = duration_secs(samples, sample_rate);
    let onsets = onset_analysis(samples, sample_rate)?;
    let onset_count = onsets.count();
    let tempo = (duration >= TEMPO_MIN_SECS && onset_count >= TEMPO_MIN_ONSETS)
        .then(|| estimate_tempo(&onsets.envelope, onsets.hop_secs))
        .flatten();
    let chroma = chromagram(samples, sample_rate)?;
    let envelope = envelope_features(samples, sample_rate);
    let features = spectral_summary(samples, sample_rate, envelope, &chroma)?;
    let playback = guess_playback(duration, onset_count, tempo, &features);
    let root = (playback == Playback::OneShot)
        .then(|| root_pitch(samples, sample_rate))
        .flatten();
    let class = classify(playback, &features, onset_count, duration, root.as_ref());
    Ok(Analysis {
        duration_secs: duration,
        sample_rate,
        peak_dbfs: peak_dbfs(samples),
        rms_dbfs: rms_dbfs(samples),
        loudness_lufs: integrated_loudness(samples, sample_rate),
        onset_count,
        tempo,
        key: estimate_key(&chroma),
        playback,
        class,
        audio_class: class,
        class_source: ClassSource::Audio,
        root_pitch: root,
        features,
    })
}
