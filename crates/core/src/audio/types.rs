//! Types shared between the UI thread and the audio thread.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
pub use studio_plugin::ExpressionKind;
use studio_plugin::{ParamId, Processor};

use crate::audio_clip::{ClipFades, STRETCH_UNITY_PPM};
use crate::automation::{AutomationPoint, AutomationScale, value_at};
use crate::config::{MAX_CHANNELS, MAX_EFFECT_SLOTS, MAX_MIXER_SENDS, MAX_MIXER_TRACKS};
use crate::error::EngineSendError;
use crate::ids::SampleId;
use crate::time::{Bpm, PlayMode, TempoMap, Tick, TimeSignature};

/// Decoded audio at the engine rate, planar.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleBuffer {
    /// Frames per second.
    pub sample_rate: u32,
    /// 1 or 2.
    pub channels: u16,
    /// Frames per channel.
    pub frames: usize,
    /// All frames of channel 0, then all frames of channel 1.
    pub data: Box<[f32]>,
}

/// Decoded buffers keyed by sample id.
#[derive(Debug, Clone, Default)]
pub struct SamplePool {
    pub(super) buffers: HashMap<SampleId, Arc<SampleBuffer>>,
}

/// Min and max pyramid used to draw waveforms.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WaveformPeaks {
    /// Frames covered.
    pub frames: usize,
    /// 1 or 2.
    pub channels: u16,
    /// Finest level first.
    pub levels: Vec<PeakLevel>,
}

/// One resolution of the pyramid.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PeakLevel {
    /// Frames summarized by each bin.
    pub frames_per_bin: u32,
    /// Per bin, one entry per channel. Mono data leaves the second unused.
    pub bins: Vec<[MinMax; 2]>,
}

/// Lowest and highest sample value in a bin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct MinMax {
    /// Lowest value.
    pub min: f32,
    /// Highest value.
    pub max: f32,
}

/// Immutable snapshot of a project that the audio thread plays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderSong {
    /// Playback tempo.
    pub tempo: Bpm,
    /// Beats per bar and beat unit, for the metronome and plugins.
    pub time_signature: TimeSignature,
    /// Channels, referenced by index.
    pub channels: Vec<RenderChannel>,
    /// Index is the position in `Project::patterns`.
    pub patterns: Vec<RenderPattern>,
    /// Sorted by start, muted clips removed.
    pub clips: Vec<RenderClip>,
    /// Indexed by mixer track number; 0 is master. The engine orders processing.
    pub mixer: Vec<RenderMixerTrack>,
    /// End of the last clip.
    pub song_length: Tick,
    /// The playlist time selection. Song playback loops over it, as FL's
    /// does; offline renders ignore it.
    pub loop_region: Option<crate::LoopRegion>,
    /// Time markers with an action, sorted by position. Song playback acts
    /// on them; offline renders ignore them.
    pub markers: Vec<RenderMarker>,
    /// One lane per automated target. Plays in song mode only.
    pub automation: Vec<RenderAutomation>,
    /// Song seconds for each tick, following the tempo lane in `automation`.
    pub tempo_map: TempoMap,
    /// Stretched or pitched audio of clips, referenced by index.
    pub clip_buffers: Vec<Arc<SampleBuffer>>,
    /// Internal controllers, at most `MAX_PEAK_CONTROLLERS`. They play in
    /// every mode, whether or not the song is playing.
    pub controllers: Vec<RenderController>,
    /// Launch grid. While enabled it plays instead of `clips`, `patterns`
    /// and `automation`.
    pub performance: super::launch::RenderPerformance,
    /// Expression curves of notes, sorted by key.
    pub curves: Vec<RenderCurve>,
}

/// A time marker song playback acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderMarker {
    /// Position in the song.
    pub at: Tick,
    /// What playback does there.
    pub action: RenderMarkerAction,
}

/// What song playback does at a marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMarkerAction {
    /// Jump to this position, the next marker.
    Skip {
        /// Where playback continues.
        to: Tick,
    },
    /// Stop with the playhead on the marker.
    Pause,
}

/// An internal controller as the audio thread sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderController {
    /// What computes the outputs.
    pub kind: RenderControllerKind,
    /// LFO added to output 0; amount 0.0 for kinds without one.
    pub lfo: crate::controller::Lfo,
    /// What the outputs drive, with each target's knob-to-value scale.
    pub targets: Vec<RenderControllerTarget>,
}

/// What computes a controller's outputs, with project ids resolved.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderControllerKind {
    /// Follows a mixer track's level.
    Peak {
        /// Mixer track whose level is followed, after its effects and
        /// before its fader.
        source: u16,
        /// Knob position in silence, 0.0 to 1.0.
        base: f32,
        /// Depth, -1.0 to 1.0.
        volume: f32,
        /// Curve bend, -1.0 to 1.0.
        tension: f32,
        /// Follower rise time in milliseconds.
        attack_ms: f32,
        /// Follower fall time in milliseconds.
        release_ms: f32,
    },
    /// A drawn envelope restarted by notes.
    Envelope {
        /// Channel index whose notes restart it; `None` when the channel is gone.
        channel: Option<u32>,
        /// Points, times in ticks from the note start.
        points: Arc<[crate::automation::AutomationPoint]>,
        /// Index of the point held while the note is held.
        sustain: Option<usize>,
    },
    /// Last note pitch (output 0) and velocity (output 1).
    Keyboard {
        /// Channel index followed; `None` when the channel is gone.
        channel: Option<u32>,
        /// Key at pitch 0.0.
        key_low: u8,
        /// Key at pitch 1.0.
        key_high: u8,
    },
    /// A compiled expression.
    Formula {
        /// Postfix steps from `parse_formula`.
        ops: Vec<crate::controller::FormulaOp>,
        /// Input knobs a, b and c.
        inputs: [f32; 3],
    },
    /// Two fixed outputs.
    Xy {
        /// Output 0.
        x: f32,
        /// Output 1.
        y: f32,
    },
}

/// One target a controller output drives.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderControllerTarget {
    /// Controller output index.
    pub output: u8,
    /// The engine target.
    pub target: RenderAutomationTarget,
    /// Knob position to plain value.
    pub scale: AutomationScale,
    /// Knob position at output 0.0.
    pub min: f32,
    /// Knob position at output 1.0.
    pub max: f32,
    /// Bend of the output-to-knob curve.
    pub curve: f32,
}

/// A channel as the audio thread sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderChannel {
    /// Audio to play, if loaded.
    pub sample: Option<Arc<SampleBuffer>>,
    /// Unpitched MIDI key.
    pub root_key: u8,
    /// Linear gain.
    pub volume: f32,
    /// -1.0 to 1.0.
    pub pan: f32,
    /// Silenced.
    pub muted: bool,
    /// Pitch offset in semitones, set by automation. Sampler voices only.
    pub pitch: f32,
    /// Mixer track index.
    pub mixer_track: u16,
    /// Engine processor slot of an instrument channel. Notes go to the
    /// processor instead of a sampler voice.
    pub instrument: Option<u32>,
    /// Cut groups, mono, portamento and arpeggiator.
    pub voice: crate::project::ChannelVoice,
    /// Channel indices a layer channel plays live notes on; empty for any
    /// other kind. Scheduled notes are fanned out when the song is built.
    pub children: Vec<u32>,
}

/// A pattern as the audio thread sees it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderPattern {
    /// Loop length.
    pub length: Tick,
    /// Sorted by start.
    pub notes: Vec<RenderNote>,
}

/// A scheduled note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderNote {
    /// Position inside the pattern.
    pub start: Tick,
    /// Duration.
    pub length: Tick,
    /// Index into `RenderSong::channels`.
    pub channel: u32,
    /// MIDI key.
    pub key: u8,
    /// 0.0 to 1.0.
    pub velocity: f32,
    /// Note-off velocity, 0.0 to 1.0.
    pub release: f32,
    /// -1.0 to 1.0.
    pub pan: f32,
    /// Porta or Slide flag of the note.
    pub glide: crate::project::Glide,
    /// Detune in cents.
    pub fine_pitch: f32,
    /// Index into `RenderSong::curves`, for a note with expression curves.
    pub curve: Option<u32>,
}

/// Where a note's expression curves come from. It stays the same when the
/// song is compiled again, so a sounding note follows edits to its curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CurveKey {
    /// Pattern of the note.
    pub pattern: crate::PatternId,
    /// Channel whose lane holds the note.
    pub channel: crate::ChannelId,
    /// The note.
    pub note: crate::NoteId,
}

/// The expression curves of one note.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderCurve {
    /// The note they belong to.
    pub key: CurveKey,
    /// The curves, shared with the project.
    pub curves: Arc<crate::NoteCurves>,
}

/// What a scheduled clip plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderClipKind {
    /// A pattern by index.
    Pattern {
        /// Index into `RenderSong::patterns`.
        pattern: u32,
        /// Ticks skipped at the start.
        offset: Tick,
    },
    /// An audio channel by index.
    Audio {
        /// Index into `RenderSong::channels`.
        channel: u32,
        /// Frames skipped at the start.
        offset_frames: u64,
        /// Fades, stretch and pitch.
        audio: RenderClipAudio,
    },
}

/// How an audio clip plays, resolved for the audio thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderClipAudio {
    /// Index into `RenderSong::clip_buffers` of the prepared audio. `None`
    /// plays the channel's sample.
    pub buffer: Option<u32>,
    /// Fades after crossfades.
    pub fades: ClipFades,
    /// Prepared audio frames per sample frame, in parts per million.
    pub buffer_ppm: u32,
    /// Playback speed of the prepared audio, in parts per million.
    pub speed_ppm: u32,
    /// Clip gain in millibels.
    pub gain_millibels: i16,
    /// Whether the prepared audio is the sample backwards.
    pub reverse: bool,
}

impl Default for RenderClipAudio {
    fn default() -> Self {
        Self {
            buffer: None,
            fades: ClipFades::default(),
            buffer_ppm: STRETCH_UNITY_PPM,
            speed_ppm: STRETCH_UNITY_PPM,
            gain_millibels: 0,
            reverse: false,
        }
    }
}

impl RenderClipAudio {
    /// The settings without the buffer index, which changes between
    /// snapshots even when the audio does not.
    pub fn identity(self) -> Self {
        Self {
            buffer: None,
            ..self
        }
    }
}

/// A clip on the song timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderClip {
    /// First tick.
    pub start: Tick,
    /// Tick after the last.
    pub end: Tick,
    /// Content.
    pub kind: RenderClipKind,
}

/// What an automation lane drives, resolved to engine indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderAutomationTarget {
    /// Channel gain by channel index.
    ChannelVolume(u32),
    /// Channel pan by channel index.
    ChannelPan(u32),
    /// Channel pitch offset by channel index.
    ChannelPitch(u32),
    /// Mixer strip gain by track number.
    MixerVolume(u16),
    /// Mixer strip pan by track number.
    MixerPan(u16),
    /// Level of the send from `track` to `to`, by track numbers.
    MixerSend {
        /// Sending track number.
        track: u16,
        /// Receiving track number.
        to: u16,
    },
    /// Wet share of an effect, by track number and chain position.
    EffectMix {
        /// Mixer track number.
        track: u16,
        /// Position in that strip's `effects`.
        index: u8,
    },
    /// Whether an effect runs, by track number and chain position.
    EffectEnabled {
        /// Mixer track number.
        track: u16,
        /// Position in that strip's `effects`.
        index: u8,
    },
    /// A processor parameter.
    Processor {
        /// Engine processor slot.
        slot: u32,
        /// Which parameter.
        param: ParamId,
    },
    /// Playback tempo.
    Tempo,
}

/// The part of the song timeline one automation clip covers.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderAutomationSpan {
    /// First tick.
    pub start: Tick,
    /// Tick after the last. The next span's start when clips overlap.
    pub end: Tick,
    /// Envelope ticks skipped at the start.
    pub offset: Tick,
    /// The envelope, shared by every clip of one automation.
    pub points: Arc<[AutomationPoint]>,
}

/// Every clip of one target, flattened to a single timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderAutomation {
    /// What the lane drives.
    pub target: RenderAutomationTarget,
    /// Envelope value to plain value.
    pub scale: AutomationScale,
    /// Sorted by start, never overlapping.
    pub spans: Vec<RenderAutomationSpan>,
}

impl RenderAutomation {
    /// The plain value at song position `tick`. After a span ends its last
    /// value holds; before the first span there is none, and the target keeps
    /// its own setting. Does not allocate.
    pub fn value_at(&self, tick: f64) -> Option<f64> {
        let after = self
            .spans
            .partition_point(|span| span.start.0 as f64 <= tick);
        let span = self.spans.get(after.checked_sub(1)?)?;
        let end = span.end.0 as f64;
        let inner = tick.min(end) - span.start.0 as f64 + span.offset.0 as f64;
        let normalized = value_at(&span.points, inner)?;
        Some(self.scale.to_plain(f64::from(normalized)))
    }
}

/// An effect in a mixer strip's chain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderEffect {
    /// Engine processor slot.
    pub slot: u32,
    /// Wet share, 0.0 to 1.0.
    pub mix: f32,
    /// Whether the effect runs. A disabled effect passes audio unchanged;
    /// switching fades between the wet and dry signal.
    pub enabled: bool,
}

impl RenderEffect {
    /// An enabled effect.
    pub fn on(slot: u32, mix: f32) -> Self {
        Self {
            slot,
            mix,
            enabled: true,
        }
    }

    /// The wet share it plays at now: its mix, or 0.0 when disabled.
    pub fn wet(self) -> f32 {
        if self.enabled { self.mix } else { 0.0 }
    }
}

/// A mixer strip as the audio thread sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderMixerTrack {
    /// Linear gain.
    pub volume: f32,
    /// -1.0 to 1.0.
    pub pan: f32,
    /// Silenced.
    pub muted: bool,
    /// Soloed.
    pub solo: bool,
    /// Destination mixer track index.
    pub route_to: u16,
    /// Effects in chain order, packed at the front.
    pub effects: [Option<RenderEffect>; MAX_EFFECT_SLOTS],
    /// Post-fader sends, packed at the front.
    pub sends: [Option<RenderSend>; MAX_MIXER_SENDS],
    /// Stereo tools applied after the effects, before the fader.
    pub stereo: RenderStereo,
}

/// A mixer track's phase, swap and separation, as the audio thread sees them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderStereo {
    /// Flip the polarity of both sides.
    pub phase_inverted: bool,
    /// Trade the left and right sides.
    pub swap: bool,
    /// Image width, `STEREO_SEPARATION_MIN` to `STEREO_SEPARATION_MAX`.
    pub separation: f32,
}

impl RenderStereo {
    /// Leaves the signal untouched.
    pub const NEUTRAL: Self = Self {
        phase_inverted: false,
        swap: false,
        separation: crate::config::DEFAULT_STEREO_SEPARATION,
    };
}

/// A post-fader send as the audio thread sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderSend {
    /// Destination mixer track index.
    pub to: u16,
    /// Linear gain.
    pub level: f32,
    /// Feeds the destination's sidechain input instead of its audio.
    pub sidechain: bool,
}

/// A processor moving to or from the audio thread. Compares by identity.
pub struct ProcessorBox(pub Box<dyn Processor>);

/// A browser preview to play.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRequest {
    /// Audio to play.
    pub buffer: Arc<SampleBuffer>,
    /// Longest length to play. `None` plays to the end.
    pub max_frames: Option<usize>,
}

/// A message from the UI thread to the audio thread.
#[derive(Debug, PartialEq)]
pub enum EngineCommand {
    /// Start the transport.
    Play,
    /// Start recording, optionally counting in before playback.
    StartRecording {
        /// Bars to count in when starting from a stopped transport; 0 for
        /// none.
        count_in_bars: u8,
        /// Keep looping over the song's time selection while recording,
        /// so each pass can become a take. Song playback otherwise plays
        /// straight through while it records.
        loop_song: bool,
    },
    /// Disarm while continuing to play.
    EndRecording,
    /// Stop and return to the start.
    Stop,
    /// Stop and keep the position.
    Pause,
    /// Move the playhead.
    SetPosition(Tick),
    /// Pattern or song playback.
    SetPlayMode(PlayMode),
    /// Pattern index looped in pattern mode.
    SetCurrentPattern(u32),
    /// Change tempo.
    SetTempo(Bpm),
    /// Toggle the metronome.
    SetMetronome(bool),
    /// Replace the song snapshot.
    SwapSong(Box<RenderSong>),
    /// Live channel change.
    SetChannelParam {
        /// Channel index.
        channel: u32,
        /// Which value.
        param: ChannelParam,
        /// New value. Booleans are 0.0 or 1.0.
        value: f32,
    },
    /// Live mixer change.
    SetMixerParam {
        /// Mixer track index.
        track: u16,
        /// Which value.
        param: MixerParam,
        /// New value. Booleans are 0.0 or 1.0.
        value: f32,
    },
    /// Live send level. A send that does not exist is ignored.
    SetMixerSendLevel {
        /// Source mixer track index.
        track: u16,
        /// Destination mixer track index.
        to: u16,
        /// Linear gain.
        level: f32,
    },
    /// Press a slot or scene. Starts a stopped transport. Ignored unless
    /// performance mode is on.
    Launch {
        /// What to press.
        target: super::launch::LaunchTarget,
        /// When it takes effect. `None` uses the project's setting.
        quantize: Option<crate::project::LaunchQuantize>,
    },
    /// Let go of a slot or scene. Only gate slots react, at once.
    ReleaseLaunch {
        /// What to let go of.
        target: super::launch::LaunchTarget,
    },
    /// Stop launched clips.
    StopLaunches {
        /// The track to stop, or `None` for all.
        track: Option<crate::ids::PlaylistTrackId>,
        /// When it takes effect. `None` uses the project's setting.
        quantize: Option<crate::project::LaunchQuantize>,
    },
    /// Start an audition note.
    NoteOn {
        /// Channel index.
        channel: u32,
        /// MIDI key.
        key: u8,
        /// 0.0 to 1.0.
        velocity: f32,
    },
    /// End an audition note.
    NoteOff {
        /// Channel index.
        channel: u32,
        /// MIDI key.
        key: u8,
    },
    /// Live pitch bend from a MIDI controller, for every note of a channel.
    /// Instruments get it as an event; sampler channels bend their voices.
    PitchBend {
        /// Channel index.
        channel: u32,
        /// -1.0 (full down) to 1.0 (full up); 0.0 is centered.
        value: f32,
    },
    /// Live expression of one held audition note, from an MPE controller.
    /// Only instruments follow it.
    NoteExpression {
        /// Channel index.
        channel: u32,
        /// MIDI key of the held note.
        key: u8,
        /// Which expression.
        kind: ExpressionKind,
        /// Semitones for bend, 0.0 to 1.0 for the rest.
        value: f32,
    },
    /// Play a browser preview.
    Preview(PreviewRequest),
    /// Stop the preview.
    StopPreview,
    /// Silence everything.
    Panic,
    /// Put a prepared processor in an engine slot. A processor already there
    /// is handed back as garbage. Send it before the song that uses the slot.
    InstallProcessor {
        /// Engine slot, below `MAX_PROCESSORS`.
        slot: u32,
        /// The new processor.
        processor: ProcessorBox,
    },
    /// Empty an engine slot and hand its processor back.
    RemoveProcessor {
        /// Engine slot.
        slot: u32,
    },
    /// Live parameter change, delivered as an event at the start of the next block.
    SetProcessorParam {
        /// Engine slot.
        slot: u32,
        /// Which parameter.
        param: ParamId,
        /// Plain value.
        value: f64,
    },
    /// Replace the live input source. The old one is handed back as garbage.
    SetMonitorInput(Option<super::monitor::MonitorInput>),
    /// Which mixer tracks hear which live input pairs.
    SetMonitorRoutes(super::monitor::MonitorRoutes),
    /// Start or stop printing a track while recording. The old capture is
    /// handed back as garbage.
    SetPrintCapture(Option<super::monitor::PrintCapture>),
}

/// A live channel value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelParam {
    /// Linear gain.
    Volume,
    /// Stereo position.
    Pan,
    /// Mute state.
    Mute,
}

/// A live mixer value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerParam {
    /// Linear gain.
    Volume,
    /// Stereo position.
    Pan,
    /// Mute state.
    Mute,
    /// Solo state.
    Solo,
}

/// Memory the audio thread hands back to be freed elsewhere.
#[derive(Debug, PartialEq)]
pub enum Garbage {
    /// A replaced song.
    Song(Box<RenderSong>),
    /// A finished voice's buffer reference.
    Sample(Arc<SampleBuffer>),
    /// A replaced or removed processor.
    Processor(ProcessorBox),
    /// A replaced live input source.
    Monitor(super::monitor::MonitorInput),
    /// A finished or replaced print capture.
    Print(super::monitor::PrintCapture),
}

/// Positions from the audio callback while recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingPosition {
    /// Playhead when recording was started.
    pub origin: Tick,
    /// Ticks since recording started, including complete pattern loops.
    pub elapsed: Tick,
    /// Estimated playback time of the first recorded transport frame.
    /// Empty during the count-in.
    pub started_at: Option<std::time::Instant>,
}

/// Engine status published after every callback.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineState {
    /// Transport running.
    pub playing: bool,
    /// Pattern or song.
    pub mode: PlayMode,
    /// Current position.
    pub playhead: Tick,
    /// Seconds from the song or pattern start to the playhead. In song mode
    /// it follows tempo automation.
    pub position_seconds: f64,
    /// Tempo playing now, after tempo automation.
    pub tempo: Bpm,
    /// Active recording or count-in.
    pub recording: Option<RecordingPosition>,
    /// Render time divided by buffer time.
    pub cpu_load: f32,
    /// Underruns counted so far.
    pub xruns: u32,
    /// Device callbacks rendered since start. It stops moving when the
    /// device stops asking for audio.
    pub callbacks: u64,
    /// Peak level per mixer track.
    pub meters: [StereoPeak; MAX_MIXER_TRACKS],
    /// RMS level per mixer track, linear, averaged over about 300 ms.
    pub rms: [StereoPeak; MAX_MIXER_TRACKS],
    /// Momentary loudness of the master output (ITU-R BS.1770, 400 ms), in
    /// LUFS. Empty below the -70 LUFS gate or before 400 ms have played.
    pub loudness: Option<f32>,
    /// Peak level per channel.
    pub channel_activity: [f32; MAX_CHANNELS],
    /// Launched clips in performance mode.
    pub launch: super::launch::LaunchState,
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            playing: false,
            mode: PlayMode::default(),
            playhead: Tick::ZERO,
            position_seconds: 0.0,
            tempo: Bpm::default(),
            recording: None,
            cpu_load: 0.0,
            xruns: 0,
            callbacks: 0,
            meters: [StereoPeak::default(); MAX_MIXER_TRACKS],
            rms: [StereoPeak::default(); MAX_MIXER_TRACKS],
            loudness: None,
            channel_activity: [0.0; MAX_CHANNELS],
            launch: Default::default(),
        }
    }
}

/// Left and right peak levels, linear.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StereoPeak {
    /// Left level.
    pub left: f32,
    /// Right level.
    pub right: f32,
}

/// The UI thread's handle to an engine.
pub trait EngineControl {
    /// Queues a command without blocking.
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError>;
    /// The most recently published state.
    fn latest_state(&mut self) -> &EngineState;
    /// Frees returned memory and reports how many items were dropped.
    fn collect_garbage(&mut self) -> usize;
}
