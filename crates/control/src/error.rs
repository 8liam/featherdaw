//! Control layer errors.

use std::path::PathBuf;

use studio_analysis::AnalysisError;
use studio_core::EditError;
use studio_engine::EngineError;
use studio_library::LibraryError;
use studio_media::MediaError;
use studio_project::ProjectError;
use studio_utils::paths::PathsError;

/// Why a command, query or request failed. A failed command leaves the
/// project unchanged.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    /// The project model rejected the edit.
    #[error(transparent)]
    Edit(#[from] EditError),
    /// A value in the command is out of range or malformed.
    #[error(transparent)]
    Invalid(#[from] Invalid),
    /// Project file IO failed.
    #[error(transparent)]
    Project(#[from] ProjectError),
    /// Library config or scanning failed.
    #[error(transparent)]
    Library(#[from] LibraryError),
    /// An audio file could not be read.
    #[error(transparent)]
    Media(#[from] MediaError),
    /// An audio file edit failed.
    #[error(transparent)]
    AudioEdit(#[from] studio_media::edit::AudioEditError),
    /// A pitch edit failed.
    #[error(transparent)]
    Pitch(#[from] studio_media::pitch::PitchError),
    /// A loop could not be decoded or sliced.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// Offline rendering failed.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// A sandboxed plugin crashed or did not start, so the render has gaps.
    #[error("a sandboxed plugin failed during the render, {owner}: {reason}")]
    PluginCrashed {
        /// Channel or slot that plays it.
        owner: String,
        /// How it ended.
        reason: String,
    },
    /// The config directory is unavailable.
    #[error(transparent)]
    Paths(#[from] PathsError),
    /// A file or folder could not be read.
    #[error("{path}: {source}")]
    Io {
        /// File involved.
        path: PathBuf,
        /// Underlying failure.
        source: std::io::Error,
    },
    /// A request line was not valid JSON for the protocol.
    #[error("malformed request: {0}")]
    Json(#[from] serde_json::Error),
    /// An id that does not exist, with the ids that do.
    #[error("{kind} {id} not found; {hint}")]
    NotFound {
        /// What kind of item, such as "channel".
        kind: &'static str,
        /// The id the request named.
        id: u64,
        /// Valid ids or where to find them.
        hint: String,
    },
    /// The processor id is not in the registry.
    #[error("unknown processor {0:?}; list_processors gives the valid ids")]
    UnknownProcessor(String),
    /// The processor is an instrument where an effect is needed, or the
    /// other way round.
    #[error(
        "processor {processor:?} is not an {wanted}; list_processors with kind {wanted} gives the valid ids"
    )]
    WrongProcessorKind {
        /// Processor id.
        processor: String,
        /// The kind the command needs, "instrument" or "effect".
        wanted: &'static str,
    },
    /// The processor has no parameter with this id.
    #[error("processor {processor:?} has no parameter {param}; valid parameter ids: {valid}")]
    UnknownParam {
        /// Processor id.
        processor: String,
        /// Parameter id.
        param: u32,
        /// Valid parameter ids, comma separated.
        valid: String,
    },
    /// The request needs the running app.
    #[error("this request needs the running app")]
    LiveOnly,
    /// Open would discard unsaved changes.
    #[error("the open project has unsaved changes; save it first")]
    Unsaved,
    /// New would discard unsaved changes, and `discard_unsaved` was not set.
    #[error(
        "the open project has unsaved changes; save it first, or pass discard_unsaved: true to drop them"
    )]
    UnsavedNew,
    /// Save was asked for a project that has no file yet.
    #[error("the project has no file; pass a path")]
    NoPath,
    /// Audio was to go next to the project file, and there is none yet.
    #[error("the project has no file to put the audio next to; pass dir, or save_project first")]
    NoRenderDir,
    /// The path is not inside a library folder.
    #[error("{0} is not inside a library folder")]
    OutsideLibrary(PathBuf),
    /// Client and server speak different protocol versions.
    #[error("protocol version {client} is not supported; the server speaks {server}")]
    ProtocolVersion {
        /// Version the client sent.
        client: u32,
        /// Version this build speaks.
        server: u32,
    },
    /// A request or response line is longer than the protocol allows.
    #[error("line of {0} bytes is over the protocol limit")]
    LineTooLong(usize),
    /// The socket path does not fit in a Unix socket address.
    #[error("socket path {0} is too long for a Unix socket")]
    SocketPathTooLong(PathBuf),
}

/// A command value that is out of range or malformed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Invalid {
    /// The effect slot holds no Visualizer or Spectrum Analyzer.
    #[error("effect slot {0} is not a Visualizer or Spectrum Analyzer")]
    NotVisualizer(u64),
    /// The effect slot holds no effect with live meters.
    #[error(
        "effect slot {0} has no level meters; hosted plugins and some built-in effects have none"
    )]
    NoMeters(u64),
    /// Readout band count outside 1..=max.
    #[error("bands {0} is outside 1..={max}", max = 128)]
    ReadoutBands(usize),
    /// Tempo outside the supported range.
    #[error("tempo {0} is outside {min}..={max} bpm", min = studio_core::TEMPO_MIN, max = studio_core::TEMPO_MAX)]
    Tempo(f64),
    /// Time signature fails the model rules.
    #[error("time signature {0}/{1} is not supported; numerator 1 to {nmax}, denominator a power of two up to {dmax}", nmax = studio_core::TIME_SIGNATURE_NUMERATOR_MAX, dmax = studio_core::TIME_SIGNATURE_DENOMINATOR_MAX)]
    TimeSignature(u8, u8),
    /// Gain outside its range or not finite.
    #[error("volume {0} is outside 0..={1}")]
    Volume(f32, f32),
    /// Pan outside -1..=1 or not finite.
    #[error("pan {0} is outside -1..=1")]
    Pan(f32),
    /// Release velocity outside 0..=1 or not finite.
    #[error("release {0} is outside 0..=1")]
    Release(f32),
    /// Mod X or Mod Y outside 0..=1 or not finite.
    #[error("modulation {0} is outside 0..=1")]
    Modulation(f32),
    /// Note fine pitch outside the cents range or not finite.
    #[error("fine pitch {0} is outside -{max}..={max} cents", max = studio_core::NOTE_FINE_PITCH_MAX)]
    FinePitch(f32),
    /// Note color group past the last one.
    #[error("note color {0} is not below {groups}", groups = studio_core::NOTE_COLOR_GROUPS)]
    NoteColor(u8),
    /// Velocity outside 0..=1 or not finite.
    #[error("velocity {0} is outside 0..=1")]
    Velocity(f32),
    /// MIDI key above 127.
    #[error("key {0} is above {max}", max = crate::config::MIDI_KEY_MAX)]
    Key(u8),
    /// A scene row outside the launch grid.
    #[error("scene {0} is out of range; scenes are 0 to {max}", max = studio_core::MAX_LAUNCH_SCENES - 1)]
    Scene(u8),
    /// A press or release without a scene.
    #[error("press and release need a scene")]
    NoScene,
    /// A note, clip, envelope, pattern or range that ends past the longest
    /// song.
    #[error(
        "ends at tick {0}, past the song limit of tick {max} ({bars} bars of 4/4)",
        max = crate::config::MAX_SONG_TICKS,
        bars = crate::config::MAX_SONG_BARS
    )]
    PastSongEnd(u64),
    /// A note or clip with zero length.
    #[error("length must be at least one tick")]
    ZeroLength,
    /// A range whose end is not after its start.
    #[error("range end {end} must be after its start {start}")]
    EmptyRange {
        /// First tick sent.
        start: u64,
        /// Last tick sent.
        end: u64,
    },
    /// Stereo separation outside its range or not finite.
    #[error("stereo separation {0} is outside {min}..={max}", min = studio_core::STEREO_SEPARATION_MIN, max = studio_core::STEREO_SEPARATION_MAX)]
    Separation(f32),
    /// Effect chain position past the end of the chain.
    #[error("effect position {0} is past the chain of {1}")]
    EffectIndex(usize, usize),
    /// Effect mix outside 0..=1 or not finite.
    #[error("mix {0} is outside 0..=1")]
    Mix(f32),
    /// Send level outside its range or not finite.
    #[error("send level {0} is outside 0..={1}")]
    SendLevel(f32, f32),
    /// Automation value outside 0..=1 or not finite.
    #[error("automation value {0} is outside 0..=1")]
    PointValue(f32),
    /// Automation tension outside -1..=1 or not finite.
    #[error("automation tension {0} is outside -1..=1")]
    Tension(f32),
    /// Too few automation points, or all at time zero.
    #[error("automation needs at least {min} points and a last point after tick 0; got {0} points", min = crate::config::MIN_AUTOMATION_POINTS)]
    TooFewPoints(usize),
    /// Processor parameter value outside its range or not finite.
    #[error("parameter {param} value {value} is outside {min}..={max}")]
    ParamValue {
        /// Parameter id.
        param: u32,
        /// Value sent.
        value: f64,
        /// Lowest allowed.
        min: f64,
        /// Highest allowed.
        max: f64,
    },
    /// A list longer than one command may carry.
    #[error("{0} items is over the limit of {1}")]
    TooMany(usize, usize),
    /// A batch with more commands than one request may carry.
    #[error("a batch of {0} commands is over the limit of {1}; split it into several batches")]
    BatchTooLong(usize, usize),
    /// Input pair past the last one a device may have.
    #[error("input pair {0} is not below {max}", max = studio_core::MAX_MONITOR_CHANNELS / 2)]
    InputPair(u8),
    /// A route or send from master, which feeds the output and nothing else.
    #[error("master (track 0) has no route or sends; route or send from an insert (1 to 32)")]
    MasterOutput,
    /// A send from a track to itself.
    #[error("mixer track {0} cannot send to itself")]
    SendToSelf(u16),
    /// Recording settings on master, which records and monitors nothing.
    #[error("master cannot be armed, monitor or print an input; use an insert (1 to 32)")]
    MasterRecording,
    /// Pattern length of zero steps.
    #[error("pattern length must be at least one step")]
    ZeroSteps,
    /// The channel is not a sampler.
    #[error("channel is not a sampler")]
    NotASampler,
    /// No clip crosses a grid line, so chop has nothing to cut.
    #[error("no clip crosses a line of that grid; pick a finer grid or longer clips")]
    NothingToChop,
    /// A root key set on a channel that has none.
    #[error(
        "root_key applies to sampler channels only; an instrument plays each note's own key, so \
         pass key to fill_steps or write the notes on the key you want"
    )]
    RootKeyNeedsSampler,
    /// Voice rules set on a layer channel, which plays no notes itself.
    #[error("a layer channel plays no notes itself; set cut, mono, porta and arp on its children")]
    LayerVoice,
    /// A note target set on a channel that is not an instrument.
    #[error(
        "note_target applies to instrument channels only; add one with add_instrument_channel \
         (any synth) and write the target notes on it"
    )]
    NoteTargetNeedsInstrument,
    /// Cut itself asked for while every cut group is in use.
    #[error("every cut group 1 to 99 is in use; clear one before turning on cut_itself")]
    NoFreeCutGroup,
    /// The channel is not a layer channel.
    #[error("channel is not a layer channel; add one with add_layer_channel")]
    NotALayer,
    /// A layer child that is a layer, the layer itself or listed twice.
    #[error(
        "channel {0} cannot be a layer child: children must be distinct channels that are not layers"
    )]
    LayerChild(u32),
    /// A channel voice setting outside its range or not finite.
    #[error("channel {name} {value} is outside {min}..={max}")]
    VoiceSetting {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: f64,
        /// Lowest allowed.
        min: f64,
        /// Highest allowed.
        max: f64,
    },
    /// The effect slot does not hold a convolver.
    #[error("effect slot holds {0}, not {CONVOLVER_ID}", CONVOLVER_ID = studio_plugin::builtin::CONVOLVER_ID)]
    NotAConvolver(String),
    /// The convolver could not load its new impulse.
    #[error("impulse could not be loaded: {0}")]
    Impulse(String),
    /// An impulse change with neither a file nor a stretch.
    #[error("give file, stretch or both")]
    NoImpulseChange,
    /// Impulse stretch outside its range or not finite.
    #[error("stretch {0} is outside {min}..={max}", min = studio_plugin::builtin::STRETCH_RANGE.0, max = studio_plugin::builtin::STRETCH_RANGE.1)]
    Stretch(f64),
    /// The effect slot holds neither Reelcut nor Slackline.
    #[error(
        "effect slot holds {0}, not {STUTTER_ID} or {SLACKLINE_ID}",
        STUTTER_ID = studio_plugin::builtin::STUTTER_ID,
        SLACKLINE_ID = studio_plugin::builtin::SLACKLINE_ID
    )]
    NotAStutter(String),
    /// A pattern number outside the effect's patterns.
    #[error("pattern {pattern} is outside 1..={max}")]
    StutterPattern {
        /// The number given.
        pattern: u8,
        /// Patterns the effect has.
        max: usize,
    },
    /// A pattern change with no curve.
    #[error("give volume, time or both")]
    NoStutterChange,
    /// A curve that cannot be drawn.
    #[error("{lane} curve: {problem}")]
    StutterCurve {
        /// Which curve.
        lane: &'static str,
        /// What is wrong with it.
        problem: String,
    },
    /// The owner does not hold a chain.
    #[error("the owner holds {0}, not a Weave ({WEAVE_ID} or {WEAVE_SYNTH_ID})", WEAVE_ID = studio_plugin::builtin::WEAVE_ID, WEAVE_SYNTH_ID = studio_plugin::builtin::WEAVE_SYNTH_ID)]
    NotAChain(String),
    /// A chain edit without changes.
    #[error("give at least one op")]
    NoChainOps,
    /// A chain edit the chain refuses.
    #[error("ops[{op}]: {error}")]
    Chain {
        /// Place in the list, from 0.
        op: usize,
        /// Why.
        error: studio_plugin::chain::ChainError,
    },
    /// A new chain node without a plugin.
    #[error("add needs processor, preset or both")]
    NoNodeProcessor,
    /// An audio cable into an instrument.
    #[error(
        "node {node} ({processor}) is an instrument and takes no audio; use to_port notes or sidechain"
    )]
    AudioIntoInstrument {
        /// The node.
        node: u32,
        /// Its processor.
        processor: String,
    },
    /// Sample path that is not an absolute path to an audio file.
    #[error("{0} is not an absolute path to an existing audio file")]
    SamplePath(std::path::PathBuf),
    /// A file Filament cannot resynthesize, with the reason.
    #[error("the file could not be analyzed: {0}")]
    Resynthesis(String),
    /// The channel is not an Atlas instrument.
    #[error("channel is not an Atlas instrument (openstudio.atlas)")]
    NotAtlas,
    /// The channel is not a synth that imports wavetables.
    #[error("channel is not a Prism or Wavetable instrument")]
    NoWavetables,
    /// A wavetable file that cannot be loaded, with the reason.
    #[error("wavetable could not be loaded: {0}")]
    Wavetable(String),
    /// Atlas layer index out of range.
    #[error("Atlas layer {0} does not exist; layers are 0 to {max}", max = studio_plugin::builtin::ATLAS_LAYERS - 1)]
    AtlasLayer(u8),
    /// Patch path that is not an absolute path to an SFZ or SF2 file.
    #[error("{0} is not an absolute path to an existing .sfz or .sf2 file")]
    PatchPath(std::path::PathBuf),
    /// Preset path that is not an absolute path to an `.ospreset` file.
    #[error("{0} is not an absolute path to an existing .ospreset file")]
    PresetPath(std::path::PathBuf),
    /// No factory preset has this id.
    #[error("no factory preset {0:?}; list_presets gives the valid ids")]
    UnknownPreset(String),
    /// A factory preset that failed to build.
    #[error("factory preset {id:?} is broken: {reason}")]
    BrokenPreset {
        /// Preset id.
        id: String,
        /// Why it failed.
        reason: String,
    },
    /// The preset is for another processor than the target plays.
    #[error(
        "preset is for {preset} but the target plays {target}; compatible factory presets: {compatible}"
    )]
    PresetProcessor {
        /// Processor the preset was saved from.
        preset: String,
        /// Processor of the channel or slot.
        target: String,
        /// Factory preset ids for the target's processor, comma separated, or "none".
        compatible: String,
    },
    /// Randomize needs a built-in processor's parameter ranges.
    #[error(
        "{0} is not a built-in processor; randomize_processor works on openstudio.* processors"
    )]
    NotBuiltin(String),
    /// Built-in processors never leave the app's process.
    #[error("{0} is built in; only CLAP, VST3 and Audio Unit plugins can be sandboxed or reloaded")]
    NotHosted(String),
    /// A patch that cannot be loaded, with the reason.
    #[error("{0}")]
    Patch(String),
    /// A bad value inside one entry of a list argument.
    #[error("{field}[{index}]: {source}")]
    Item {
        /// List argument, such as "notes".
        field: &'static str,
        /// Position of the entry, from 0.
        index: usize,
        /// What is wrong with it.
        source: Box<Invalid>,
    },
    /// The clip does not play audio.
    #[error("clip {0} is not an audio clip")]
    NotAudioClip(u64),
    /// An audio edit that names no file to read.
    #[error("give source, or replace with a clip or channel that plays an audio file")]
    NoEditSource,
    /// An audio edit that names no file to write.
    #[error("give output, or replace to save beside the project")]
    NoEditOutput,
    /// An edited file can go to one place only.
    #[error("give place or replace, not both")]
    PlaceAndReplace,
    /// A normalize with both kinds of target.
    #[error("give peak_db or lufs, not both")]
    NormalizeTargets,
    /// A fade longer than its clip.
    #[error("fade of {fade} ticks is longer than the clip's {length} ticks")]
    FadeLength {
        /// Fade length sent.
        fade: u64,
        /// Clip length.
        length: u64,
    },
    /// Pitch shift outside its range.
    #[error("pitch shift of {0} cents is outside {min}..={max}", min = studio_core::CLIP_PITCH_CENTS_MIN, max = studio_core::CLIP_PITCH_CENTS_MAX)]
    ClipPitch(i32),
    /// Clip stretch ratio outside its range or not finite.
    #[error("stretch ratio {0} is outside {min}..={max}", min = studio_core::STRETCH_RATIO_MIN, max = studio_core::STRETCH_RATIO_MAX)]
    ClipStretch(f64),
    /// Clip gain outside its range or not finite.
    #[error("clip gain {0} dB is outside {min}..={max} dB", min = studio_core::CLIP_GAIN_MILLIBELS_MIN / 100, max = studio_core::CLIP_GAIN_MILLIBELS_MAX / 100)]
    ClipGain(f32),
    /// Following the tempo without a known source tempo.
    #[error("clip {0} has no source tempo to follow the song from; send source_bpm")]
    NoSourceTempo(u64),
    /// A number that is NaN or infinite.
    #[error("value must be a finite number")]
    NonFinite,
    /// MPE member count or bend range outside its limits.
    #[error("members must be 1 to {members} and bend_range 1 to {range}", members = studio_core::MPE_MEMBERS_MAX, range = studio_core::MPE_BEND_RANGE_MAX)]
    Mpe,
    /// Note bend, pressure or timbre points out of order, out of range or
    /// too many.
    #[error("note curves need at most {points} points in rising tick order; bend is -{bend}..={bend} semitones, pressure and timbre are 0..=1", points = studio_core::NOTE_CURVE_POINTS_MAX, bend = studio_core::NOTE_BEND_MAX)]
    NoteCurves,
    /// Swing outside its range or not finite.
    #[error("swing {0} is outside 0..={max}", max = studio_core::SWING_MAX)]
    Swing(f32),
    /// Channel loop length outside 1 to `MAX_LOOP_STEPS`.
    #[error("loop_steps {0} is outside 1..={max}", max = studio_core::MAX_LOOP_STEPS)]
    LoopSteps(u32),
    /// Channel group name too long or blank.
    #[error("group names are 1 to {max} characters", max = studio_core::MAX_CHANNEL_GROUP_CHARS)]
    ChannelGroup,
    /// No channel is in the filter group.
    #[error("no channel is in group {group:?}; groups in use: [{groups}]")]
    NoChannelGroup {
        /// The group asked for.
        group: String,
        /// Groups channels are in.
        groups: String,
    },
    /// Random step density outside 0 to 1 or not finite.
    #[error("density {0} is outside 0..=1")]
    StepDensity(f32),
    /// Fill spacing of zero steps.
    #[error("fill spacing must be at least one step")]
    ZeroFillSpacing,
    /// Fill offset not below the spacing.
    #[error("fill offset {offset} must be below the spacing {every}")]
    FillOffset {
        /// Requested first step.
        offset: u32,
        /// Requested spacing.
        every: u32,
    },
    /// Grid slice count outside 1 to 64.
    #[error("slice count {0} is outside 1..={max}", max = studio_plugin::builtin::MAX_SLICES)]
    SliceCount(u32),
    /// A slicing setting outside its range or not finite.
    #[error("slicing {name} {value} is outside {min}..={max}")]
    SliceSetting {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: f64,
        /// Lowest allowed.
        min: f64,
        /// Highest allowed.
        max: f64,
    },
    /// A slice marker outside the loop.
    #[error("slice start {0} s is outside the loop, which is {1:.3} s long")]
    SliceMarker(f64, f64),
    /// A slice range that is empty, reversed or outside the file.
    #[error("slice {0}..{1} s is not a range inside the file")]
    SliceRange(f64, f64),
    /// Two slice ranges with one start.
    #[error("two slices start at {0:.4} s; give each its own start")]
    SliceStartTwice(f64),
    /// A channel without an audio file to read.
    #[error("channel {0} plays no audio file; use a sampler, audio clip or slicer channel")]
    NoAudio(u32),
    /// The part of a file a clip plays holds no audio.
    #[error("{0} has no audio in that part")]
    EmptyAudio(PathBuf),
    /// A chop order with no slices in it.
    #[error("the order needs at least one slice")]
    EmptyOrder,
    /// Chop hits that do not ascend, or start past the end.
    #[error("rhythm tick {0} is out of order or past the length; hits must ascend")]
    RhythmOrder(u64),
    /// Both a rhythm and a grid.
    #[error("pass either grid or rhythm, not both")]
    GridAndRhythm,
    /// A roll on a hit that does not exist.
    #[error("hit {0} does not exist; the pattern has {1} hits, counted from 0")]
    NoSuchHit(usize, usize),
    /// Resampling the master track.
    #[error("mixer track 0 is the master; resample the song instead")]
    ResampleMaster,
    /// Nothing audible to replace in the range.
    #[error("the source plays nothing in that range, so there is nothing to replace")]
    NothingToReplace,
    /// No playlist track without clips in the range.
    #[error("every playlist track has clips in that range; pass track")]
    NoFreeTrack,
    /// A layer that plays both into and past a mixer track.
    #[error(
        "layer channel {0} only partly plays through mixer track {1}; resample that layer or use mode place"
    )]
    PartialLayer(u32, u16),
    /// Rack position past the last channel.
    #[error("rack position {0} is past the last channel")]
    RackPosition(usize),
    /// An LFO fill setting outside its range or not finite.
    #[error("lfo {name} {value} is outside {min}..={max}")]
    LfoSetting {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: f64,
        /// Lowest allowed.
        min: f64,
        /// Highest allowed.
        max: f64,
    },
    /// A controller setting outside its range or not finite.
    #[error("controller {name} {value} is outside {min}..={max}")]
    PeakSetting {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: f32,
        /// Lowest allowed.
        min: f32,
        /// Highest allowed.
        max: f32,
    },
    /// Controller number above 127.
    #[error("controller number {0} is above 127")]
    ControllerNumber(u8),
    /// MIDI channel above 15.
    #[error("MIDI channel {0} is above 15; channels are 0 to 15")]
    MidiChannel(u8),
    /// Link settings out of range.
    #[error(
        "link settings out of range: min and max are 0 to 1, pitch_bend links use cc 0, and \
         relative encoder modes need source cc, and \
         transport targets take no feedback"
    )]
    ControllerLinkSettings,
    /// No link listens to this controller.
    #[error("no controller link on cc {cc} {channel}; list_controller_links shows the links")]
    NoControllerLink {
        /// Controller number.
        cc: u8,
        /// "on every channel" or "on channel N".
        channel: String,
    },
    /// Package path that is not an absolute .zip path.
    #[error("{0} is not an absolute path to a .zip file")]
    PackagePath(std::path::PathBuf),
    /// FL Studio project path that is not an absolute .flp path.
    #[error("{0} is not an absolute path to a .flp file")]
    FlpPath(std::path::PathBuf),
    /// Folder to unpack into that is not absolute.
    #[error("{0} is not an absolute folder path")]
    PackageFolder(std::path::PathBuf),
    /// MIDI file path that is not absolute.
    #[error("{0} is not an absolute path to a .mid file")]
    MidiPath(std::path::PathBuf),
    /// Notes cannot go into an audio clip channel.
    #[error("channel plays audio clips and has no piano roll")]
    NoPianoRoll,
    /// A pattern envelope plays with its pattern and takes no clip.
    #[error("give pattern or place, not both: a pattern envelope plays wherever its pattern plays")]
    PatternEnvelopeClip,
    /// Render sample rate outside the supported range.
    #[error(
        "sample rate {0} is outside {min}..={max}",
        min = studio_plugin::config::MIN_SAMPLE_RATE,
        max = crate::config::RENDER_SAMPLE_RATE_MAX
    )]
    SampleRate(u32),
    /// Render path whose extension does not match the format.
    #[error(
        "{path} does not end in .{extension}, the extension of the {format:?} format; change the path or the format"
    )]
    FormatExtension {
        /// Path given.
        path: PathBuf,
        /// Format asked for.
        format: crate::model::AudioFormatSpec,
        /// Extension the format uses.
        extension: &'static str,
    },
    /// Render path with no extension that names a format.
    #[error("{0} does not end in .wav, .flac, .mp3 or .ogg; pass format or fix the extension")]
    UnknownFormat(PathBuf),
    /// Float bit depth asked of a format that only stores integers.
    #[error("{0:?} stores pcm16 or pcm24 only; float32 is WAV only")]
    FloatDepth(crate::model::AudioFormatSpec),
    /// Ogg quality outside oggenc's range.
    #[error("ogg quality {0} is outside {min}..={max}", min = crate::config::OGG_QUALITY_MIN, max = crate::config::OGG_QUALITY_MAX)]
    OggQuality(i8),
    /// A level setting outside its range.
    #[error("{name} {value} is outside {min}..={max}")]
    Level {
        /// Setting name, as the request spells it.
        name: &'static str,
        /// Value given.
        value: f32,
        /// Lowest value accepted.
        min: f32,
        /// Highest value accepted.
        max: f32,
    },
    /// A loop region render with no loop region set.
    #[error("the playlist has no loop region; set one with set_loop_region or pass a ticks range")]
    NoLoopRegion,
    /// A folder that is not absolute or does not exist.
    #[error("{0} is not an absolute path to an existing folder")]
    Folder(PathBuf),
    /// Consolidate called with no clips.
    #[error("pass at least one pattern or audio clip id to consolidate")]
    NoClips,
    /// Consolidate called on an automation clip.
    #[error("clip {0} is an automation clip; only pattern and audio clips can be consolidated")]
    ConsolidateAutomation(u64),
    /// A formula that does not parse.
    #[error("formula: {0}")]
    Formula(#[from] studio_core::FormulaError),
    /// A controller setting that does not apply to the controller's kind.
    #[error("setting {setting} does not apply to a {kind} controller")]
    ControllerSetting {
        /// Setting name.
        setting: &'static str,
        /// Controller kind.
        kind: &'static str,
    },
    /// A link from an output the controller does not have.
    #[error("output {output} does not exist; this controller has {outputs} output(s)")]
    ControllerOutput {
        /// Output sent.
        output: u8,
        /// Outputs the controller has.
        outputs: u8,
    },
    /// A keyboard key range whose top is not above its bottom.
    #[error("key range {low}..{high} is empty; key_high must be above key_low")]
    KeyRange {
        /// Lowest key.
        low: u8,
        /// Highest key.
        high: u8,
    },
    /// A piano roll tool setting outside its range or not finite.
    #[error("{name} {value} is outside {min}..={max}")]
    NoteTool {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: f64,
        /// Lowest allowed.
        min: f64,
        /// Highest allowed.
        max: f64,
    },
    /// A piano roll tool length in ticks below the smallest that works.
    #[error("{name} {value} is below the smallest, {min} ticks")]
    NoteToolTicks {
        /// Setting name.
        name: &'static str,
        /// Value sent.
        value: u64,
        /// Lowest allowed.
        min: u64,
    },
    /// A sampler channel where an instrument with a processor is needed.
    #[error(
        "channel {0} plays its sample without a processor; change a parameter with set_processor_param first, which turns it into an openstudio.sampler instrument channel"
    )]
    PlainSampler(u32),
    /// Automation of a send that does not exist.
    #[error("mixer track {track} has no send to track {to}; add it with set_mixer_send first")]
    NoSend {
        /// Source mixer track.
        track: u16,
        /// Destination mixer track.
        to: u16,
    },
    /// Audio to MIDI heard nothing to write.
    #[error("no notes were found in {0}; try another mode or a higher sensitivity")]
    NoNotesHeard(PathBuf),
    /// Audio to MIDI of a very long file.
    #[error("the audio is {0:.0} seconds long; {1:.0} is the most that can be converted")]
    AudioTooLong(f64, f64),
    /// A pitch edit needs exactly one source.
    #[error("give either clip or source")]
    PitchSource,
    /// A render of an unchanged file.
    #[error("nothing is changed, so there is nothing to render; add edits or correction")]
    NoPitchEdits,
    /// Splits, joins and edge moves work on one note.
    #[error("split_at, join, start and end need a note index")]
    PitchNoteNeeded,
    /// A note moved two ways at once.
    #[error("give either key or semitones")]
    PitchTarget,
    /// One entry of a pitch edit list failed.
    #[error("edits[{index}]: {message}")]
    PitchEdit {
        /// Index in the list.
        index: usize,
        /// What was wrong.
        message: String,
    },
    /// An envelope controller point later than the longest envelope.
    #[error("envelope point at tick {0} is past the {max}-tick limit", max = studio_core::MAX_ENVELOPE_CONTROLLER_TICKS)]
    EnvelopeTime(u64),
    /// An envelope sustain point past the last point.
    #[error("sustain point {0} is past the last envelope point")]
    SustainPoint(u16),
}

impl Invalid {
    /// Marks this error as coming from entry `index` of list argument `field`.
    pub fn at(self, field: &'static str, index: usize) -> Self {
        Self::Item {
            field,
            index,
            source: Box::new(self),
        }
    }
}
