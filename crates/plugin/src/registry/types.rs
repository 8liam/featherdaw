//! Factory, controller and registry types.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::builtin::ChainController;
use crate::error::PluginError;
use crate::layout::CurvePoints;
use crate::param::{ParamDescriptor, ParamId};
use crate::processor::{ProcessSetup, Processor};
use crate::state::{ProcessorId, ProcessorState, StateBlob};

use super::lists::ParamLists;

/// Whether a processor makes sound from notes or changes audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessorKind {
    /// Plays notes on an instrument channel.
    Instrument,
    /// Processes audio in a mixer insert slot.
    Effect,
}

/// What the registry knows about a processor kind before creating one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessorInfo {
    /// Stable id saved in projects.
    pub id: ProcessorId,
    /// Display name.
    pub name: String,
    /// Maker, for hosted plugins.
    pub vendor: String,
    /// Instrument or effect.
    pub kind: ProcessorKind,
}

/// The UI-thread half of a processor instance: what the generic editor and
/// project saving need while the processor itself lives on the audio thread.
/// It mirrors the VST3 controller and the main-thread side of a CLAP plugin.
pub trait Controller {
    /// Every parameter, in display order.
    fn params(&self) -> &[ParamDescriptor];

    /// Text for a value. The default formats from the descriptor.
    fn format_value(&self, id: ParamId, value: f64) -> String {
        self.params()
            .iter()
            .find(|param| param.id == id)
            .map_or_else(|| value.to_string(), |param| param.format(value))
    }

    /// The processor's own data for saving, called before a project is saved.
    /// Built-ins keep everything in parameters and return an empty blob; a
    /// hosted plugin returns its state chunk. `None` means the state could
    /// not be read this time, and the host keeps the blob it saved last.
    fn save_blob(&mut self) -> Option<StateBlob> {
        Some(StateBlob::default())
    }

    /// Applies a changed blob to the running processor, so an edit does not
    /// need a new instance that starts from silence. Returns false when it
    /// cannot, and the host creates the processor again.
    fn load_blob(&mut self, blob: &StateBlob) -> bool {
        let _ = blob;
        false
    }

    /// The live spectrum of the processor's output, for an analyzer behind
    /// its editor curve: points with `x` (log frequency) and `y` (level) in 0
    /// to 1. `None` for processors without one.
    fn spectrum(&self) -> Option<CurvePoints> {
        None
    }

    /// The live spectra and band gains of a dynamic equaliser, for its graph.
    /// `None` for other processors.
    fn equalizer(&self) -> Option<EqualizerReadout> {
        None
    }

    /// A coarse overview of the sample the processor plays, for a sample
    /// display in its editor: peak levels 0 to 1, oldest first. `None` for
    /// processors without a sample.
    fn sample_overview(&self) -> Option<Arc<[f32]>> {
        None
    }

    /// The frames of the wavetable file oscillator `oscillator` imports, for
    /// its editor display: cycles of evenly spaced samples, first frame
    /// first. `None` without a file.
    fn imported_frames(&self, oscillator: usize) -> Option<Arc<[Vec<f32>]>> {
        let _ = oscillator;
        None
    }

    /// The live meters of an effect: input and output peaks, gain reduction
    /// and the stereo picture. `None` for processors without them.
    fn meters(&self) -> Option<crate::visual::MeterReading> {
        None
    }

    /// Main-thread housekeeping for hosted plugins: callbacks the plugin asked
    /// for, timers and editor resizes. The host calls it often while an
    /// instance exists, and more often while its editor is open.
    fn idle(&mut self) {}

    /// Moves parameter changes the plugin made itself, for example from its
    /// own editor, into `out`, oldest first. The host turns them into project
    /// edits so they are saved and can be undone.
    fn drain_param_changes(&mut self, out: &mut Vec<ParamChange>) {
        let _ = out;
    }

    /// Tells the controller the host changed a parameter, after an edit, undo
    /// or knob drag, so an open plugin editor can follow. The processor gets
    /// the value separately.
    fn host_param_changed(&mut self, id: ParamId, value: f64) {
        let _ = (id, value);
    }

    /// The live audio a built-in visualizer publishes for its display, or
    /// `None` for processors without one.
    fn visual_tap(&self) -> Option<Arc<crate::visual::VisualTap>> {
        None
    }

    /// Whether the plugin has its own editor window.
    fn has_editor(&self) -> bool {
        false
    }

    /// Opens the plugin's own editor in a window titled `title`, or brings it
    /// to the front.
    fn open_editor(&mut self, title: &str) -> Result<(), PluginError> {
        let _ = title;
        Err(PluginError::NoEditor)
    }

    /// Closes the plugin's editor window if it is open.
    fn close_editor(&mut self) {}

    /// Whether the plugin's editor window is open.
    fn editor_open(&self) -> bool {
        false
    }

    /// Whether the plugin's editor window has the keyboard.
    fn editor_focused(&self) -> bool {
        false
    }

    /// A live value the processor reports for its editor, such as the
    /// pitch a tuner hears. `None` for processors that report nothing.
    fn readout(&self) -> Option<Readout> {
        None
    }

    /// The nodes inside a chain processor, or `None` for other processors.
    fn chain(&self) -> Option<&ChainController> {
        None
    }

    /// The nodes inside a chain processor, to change them.
    fn chain_mut(&mut self) -> Option<&mut ChainController> {
        None
    }

    /// Whether the plugin runs in a helper process, and whether that helper
    /// is still alive.
    fn sandbox(&self) -> SandboxStatus {
        SandboxStatus::Off
    }
}

/// Where a processor runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxStatus {
    /// Inside the app.
    Off,
    /// In a helper process that is running.
    Running,
    /// Its helper process ended or hung. The processor plays silence until
    /// it is created again.
    Crashed {
        /// How the helper ended, for the user.
        reason: String,
    },
}

/// What a dynamic equaliser shows live.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EqualizerReadout {
    /// Spectrum of the input, as `Controller::spectrum` returns it.
    pub before: CurvePoints,
    /// Spectrum of the output.
    pub after: CurvePoints,
    /// Gain change of each band's dynamics now, in dB: negative while it cuts.
    pub band_gains: Vec<f32>,
    /// Rate the processor runs at; 0 before it is prepared.
    pub sample_rate: f32,
}

/// A live value a processor reports to its editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Readout {
    /// The pitch a tuner hears, or `None` while the input has no clear pitch.
    Pitch(Option<PitchReading>),
    /// What a pitch corrector hears and the note it pulls it to, or `None`
    /// while the input has no clear pitch.
    Correction(Option<CorrectionReading>),
    /// Gain meters of a dynamics or volume-shaping effect, and where its
    /// drawn cycle is playing.
    Gain(GainReadout),
    /// The pitches a harmonizer hears and sings.
    Harmony(HarmonyReading),
    /// Where each envelope of a slot-switching effect plays.
    Slots(SlotReadout),
}

/// What a harmonizer hears and sings. `None` is no clear pitch, or a silent
/// voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonyReading {
    /// The lead, as it comes in.
    pub lead: Option<PitchReading>,
    /// Each harmony voice.
    pub voices: [Option<PitchReading>; crate::config::HARMONY_VOICES],
}

/// The playing slot of a time and a volume envelope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotReadout {
    /// The time envelope.
    pub time: SlotPlay,
    /// The volume envelope.
    pub volume: SlotPlay,
}

/// One envelope's playing slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotPlay {
    /// Slot, from 0.
    pub slot: usize,
    /// Where the playhead sits in the cycle, 0 to 1.
    pub phase: f32,
}

/// A pitch corrector's view of its input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrectionReading {
    /// The pitch heard.
    pub input: PitchReading,
    /// MIDI key the input is pulled to.
    pub target: u8,
    /// Shift applied right now, in cents.
    pub shift_cents: f32,
}

/// Live gain meters, left to right, and an optional playhead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainReadout {
    /// Where the playhead sits in the cycle the editor curve draws, 0 to 1,
    /// or `None` while nothing plays (or the effect draws no cycle).
    pub cycle: Option<f32>,
    /// Meters; unused places are `None`.
    pub meters: [Option<GainMeter>; crate::config::MAX_GAIN_METERS],
}

/// One gain meter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainMeter {
    /// Short name under the meter.
    pub label: &'static str,
    /// Gain in dB: below zero is reduction, above zero is boost.
    pub db: f32,
}

/// A detected pitch, against the nearest equal-tempered note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchReading {
    /// Frequency in Hz.
    pub frequency: f32,
    /// Nearest MIDI key.
    pub key: u8,
    /// Cents from that key, -50 to 50.
    pub cents: f32,
}

/// Where a parameter change made by the plugin sits in a user gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamChangeKind {
    /// The user grabbed a control. The value is the one before the change.
    Begin,
    /// A new value, inside a gesture or on its own.
    Value,
    /// The user let go. The value is the final one.
    End,
}

/// A parameter change a plugin made itself.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParamChange {
    /// Which parameter.
    pub id: ParamId,
    /// Plain value inside the descriptor's range.
    pub value: f64,
    /// Gesture phase.
    pub kind: ParamChangeKind,
}

/// A new processor and its controller, created together.
pub struct ProcessorInstance {
    /// Moves to the audio thread after `prepare`.
    pub processor: Box<dyn Processor>,
    /// Stays on the UI thread.
    pub controller: Box<dyn Controller>,
}

/// Creates processors of one kind.
pub trait ProcessorFactory: Send + Sync {
    /// Id, name and kind.
    fn info(&self) -> &ProcessorInfo;

    /// Creates an instance restored from `state`: the blob is loaded, then the
    /// parameter values are applied. The host calls `prepare` afterwards.
    /// Called on the UI thread.
    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError>;

    /// Creates an instance and prepares its processor for `setup`. Hosted
    /// plugins override this, since they are activated with the sample rate
    /// and block size from the start. Called on the UI thread.
    fn create_prepared(
        &self,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        let mut instance = self.create(state)?;
        instance.processor.prepare(setup);
        Ok(instance)
    }

    /// `create_prepared` for a processor that plays other processors, which
    /// it creates from `registry`.
    fn create_in(
        &self,
        registry: &Registry,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        let _ = registry;
        self.create_prepared(state, setup)
    }

    /// Whether `create_sandboxed` runs the processor in a helper process.
    fn can_sandbox(&self) -> bool {
        false
    }

    /// `create_prepared` in a helper process, so a crash of the plugin does
    /// not end the app. Called only when `can_sandbox` returns true.
    fn create_sandboxed(
        &self,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        self.create_prepared(state, setup)
    }
}

/// Every processor kind the host can create, keyed by id.
#[derive(Clone, Default)]
pub struct Registry {
    pub(super) factories: Vec<Arc<dyn ProcessorFactory>>,
    pub(super) sandbox_default: bool,
    pub(super) lists: ParamLists,
}
