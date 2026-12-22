//! Sampling: measuring audio, chopping it onto keys, turning it into notes
//! and resampling the song back to audio.

use studio_control::{
    AnalyzeAudioSpec, AudioToMidiSpec, ChopAudioSpec, RequestPayload, ResampleModeSpec,
    ResampleSpec, Response, SessionCommand,
};

use super::audio::renders_folder;
use super::registry::{Effect, ToolRegistry, ToolResult};
use super::variant::run;
use crate::backend::Studio;
use crate::error::ToolError;

fn analyze_audio(studio: &mut Studio, args: AnalyzeAudioSpec) -> ToolResult {
    run(
        studio,
        RequestPayload::Session(SessionCommand::AnalyzeAudio(args)),
    )
}

fn chop_audio(studio: &mut Studio, args: ChopAudioSpec) -> ToolResult {
    run(
        studio,
        RequestPayload::Session(SessionCommand::ChopAudio(args)),
    )
}

fn audio_to_midi(studio: &mut Studio, args: AudioToMidiSpec) -> ToolResult {
    run(
        studio,
        RequestPayload::Session(SessionCommand::AudioToMidi(args)),
    )
}

/// Whether the project has a file, so audio can go next to it.
fn saved(studio: &mut Studio) -> Result<bool, ToolError> {
    match studio.request(RequestPayload::Status)? {
        Response::Status(status) => Ok(status.path.is_some()),
        other => Err(ToolError::Unexpected(format!("{other:?}"))),
    }
}

/// A file nothing plays yet goes to the Renders library folder, where the
/// other tools may read it. So does the audio of a project with no folder.
fn resample(studio: &mut Studio, mut args: ResampleSpec) -> ToolResult {
    if args.dir.is_none() && (args.mode == ResampleModeSpec::File || !saved(studio)?) {
        args.dir = Some(renders_folder()?);
    }
    run(
        studio,
        RequestPayload::Session(SessionCommand::Resample(args)),
    )
}

/// Registers the sampling tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<AnalyzeAudioSpec, _>(
        "analyze_audio",
        "Measure a library file, an audio clip or a channel's sample: bpm, key, loudness, onsets \
         and segments (syllables by default) with level and pitch. Times are seconds in the \
         file; tempo, key and pitch are estimates.",
        Effect::Read,
        analyze_audio,
    );
    registry.add::<ChopAudioSpec, _>(
        "chop_audio",
        "Cut audio by syllables, onsets, grid, beats, markers or ranges into a Loop Slicer \
         channel, one key per slice, and set reverse, pitch, formant, stretch, gain and fades \
         per slice. Then play it with chop_pattern or write_notes. Reloading a channel resets \
         its slice settings.",
        Effect::Edit,
        chop_audio,
    );
    registry.add::<AudioToMidiSpec, _>(
        "audio_to_midi",
        "Turn a library file, an audio clip or a channel's sample into pattern notes: a melody, \
         chords, or a drum loop as kick, snare and hat steps. A clip's notes line up with it when \
         the pattern starts where it does. Estimates: check the notes.",
        Effect::Edit,
        audio_to_midi,
    );
    registry.add::<ResampleSpec, _>(
        "resample",
        "Render a range of the song, a mixer track or a channel to a WAV with its effects, and \
         place it as an audio clip (mode place), also take the source out of that range \
         (replace), or only write it (file). Chop the result again from the returned clip or \
         path. dir defaults to Rendered next to the saved project, or to the Renders library \
         folder for mode file and unsaved projects.",
        Effect::Edit,
        resample,
    );
}
