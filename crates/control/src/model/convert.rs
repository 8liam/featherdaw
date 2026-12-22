//! Conversions between wire forms and model types.

use studio_core::{
    AutomationTarget, ChannelAutomation, ChannelIcon, ChopGrid, ClipStretch, CurveShape, FadeCurve,
    Glide, MixerAutomation, MpeMode, PanelKind, PlayMode, ProcessorKey, SOURCE_BPM_SCALE,
    STRETCH_UNITY_PPM, SampleTarget, SlotAutomation, StretchMode, ThemeChoice, TrackMode,
};
use studio_engine::{BitDepth, LevelMode, TailMode};
use studio_plugin::{ParamId, ProcessorKind};
use studio_project::BuiltinTemplate;

use super::types::*;

impl From<ProcessorOwner> for ProcessorKey {
    fn from(owner: ProcessorOwner) -> Self {
        match owner {
            ProcessorOwner::Channel { channel } => Self::Channel(channel),
            ProcessorOwner::Effect { slot } => Self::Effect(slot),
        }
    }
}

impl From<ProcessorKey> for ProcessorOwner {
    fn from(key: ProcessorKey) -> Self {
        // A plugin inside a chain is reached through the chain's owner.
        match key {
            ProcessorKey::Channel(channel) | ProcessorKey::ChannelNode { channel, .. } => {
                Self::Channel { channel }
            }
            ProcessorKey::Effect(slot) | ProcessorKey::EffectNode { slot, .. } => {
                Self::Effect { slot }
            }
        }
    }
}

impl From<AutomationTargetSpec> for AutomationTarget {
    fn from(spec: AutomationTargetSpec) -> Self {
        let channel = |channel, param| Self::Channel { channel, param };
        let mixer = |track, param| Self::MixerTrack { track, param };
        match spec {
            AutomationTargetSpec::ChannelVolume { channel: id } => {
                channel(id, ChannelAutomation::Volume)
            }
            AutomationTargetSpec::ChannelPan { channel: id } => channel(id, ChannelAutomation::Pan),
            AutomationTargetSpec::ChannelPitch { channel: id } => {
                channel(id, ChannelAutomation::Pitch)
            }
            AutomationTargetSpec::MixerVolume { track } => mixer(track, MixerAutomation::Volume),
            AutomationTargetSpec::MixerPan { track } => mixer(track, MixerAutomation::Pan),
            AutomationTargetSpec::SendLevel { track, to } => Self::SendLevel { track, to },
            AutomationTargetSpec::EffectMix { slot } => Self::EffectSlot {
                slot,
                param: SlotAutomation::Mix,
            },
            AutomationTargetSpec::EffectEnabled { slot } => Self::EffectSlot {
                slot,
                param: SlotAutomation::Enabled,
            },
            AutomationTargetSpec::ProcessorParam { owner, param } => Self::Processor {
                owner: owner.into(),
                param: ParamId(param),
            },
            AutomationTargetSpec::Tempo => Self::Tempo,
        }
    }
}

impl From<AutomationTarget> for AutomationTargetSpec {
    fn from(target: AutomationTarget) -> Self {
        match target {
            AutomationTarget::Channel { channel, param } => match param {
                ChannelAutomation::Volume => Self::ChannelVolume { channel },
                ChannelAutomation::Pan => Self::ChannelPan { channel },
                ChannelAutomation::Pitch => Self::ChannelPitch { channel },
            },
            AutomationTarget::MixerTrack { track, param } => match param {
                MixerAutomation::Volume => Self::MixerVolume { track },
                MixerAutomation::Pan => Self::MixerPan { track },
            },
            AutomationTarget::SendLevel { track, to } => Self::SendLevel { track, to },
            AutomationTarget::EffectSlot { slot, param } => match param {
                SlotAutomation::Mix => Self::EffectMix { slot },
                SlotAutomation::Enabled => Self::EffectEnabled { slot },
            },
            AutomationTarget::Processor { owner, param } => Self::ProcessorParam {
                owner: owner.into(),
                param: param.0,
            },
            AutomationTarget::Tempo => Self::Tempo,
        }
    }
}

impl From<CurveSpec> for CurveShape {
    fn from(spec: CurveSpec) -> Self {
        match spec {
            CurveSpec::Single => Self::Single,
            CurveSpec::Hold => Self::Hold,
            CurveSpec::Smooth => Self::Smooth,
            CurveSpec::Stairs => Self::Stairs,
            CurveSpec::Double => Self::DoubleCurve,
            CurveSpec::Pulse => Self::Pulse,
        }
    }
}

impl From<CurveShape> for CurveSpec {
    fn from(shape: CurveShape) -> Self {
        match shape {
            CurveShape::Single => Self::Single,
            CurveShape::Hold => Self::Hold,
            CurveShape::Smooth => Self::Smooth,
            CurveShape::Stairs => Self::Stairs,
            CurveShape::DoubleCurve => Self::Double,
            CurveShape::Pulse => Self::Pulse,
        }
    }
}

impl From<MpeModeSpec> for MpeMode {
    fn from(spec: MpeModeSpec) -> Self {
        match spec {
            MpeModeSpec::Auto => Self::Auto,
            MpeModeSpec::Off => Self::Off,
            MpeModeSpec::Lower => Self::Lower,
            MpeModeSpec::Upper => Self::Upper,
        }
    }
}

impl From<MpeMode> for MpeModeSpec {
    fn from(mode: MpeMode) -> Self {
        match mode {
            MpeMode::Auto => Self::Auto,
            MpeMode::Off => Self::Off,
            MpeMode::Lower => Self::Lower,
            MpeMode::Upper => Self::Upper,
        }
    }
}

impl From<GlideSpec> for Glide {
    fn from(spec: GlideSpec) -> Self {
        match spec {
            GlideSpec::Off => Self::Off,
            GlideSpec::Slide => Self::Slide,
            GlideSpec::Portamento => Self::Portamento,
        }
    }
}

impl From<Glide> for GlideSpec {
    fn from(glide: Glide) -> Self {
        match glide {
            Glide::Off => Self::Off,
            Glide::Slide => Self::Slide,
            Glide::Portamento => Self::Portamento,
        }
    }
}

impl From<MarkerActionSpec> for studio_core::MarkerAction {
    fn from(spec: MarkerActionSpec) -> Self {
        match spec {
            MarkerActionSpec::None => Self::None,
            MarkerActionSpec::Skip => Self::Skip,
            MarkerActionSpec::Pause => Self::Pause,
        }
    }
}

impl From<studio_core::MarkerAction> for MarkerActionSpec {
    fn from(action: studio_core::MarkerAction) -> Self {
        match action {
            studio_core::MarkerAction::None => Self::None,
            studio_core::MarkerAction::Skip => Self::Skip,
            studio_core::MarkerAction::Pause => Self::Pause,
        }
    }
}

impl From<PlayModeSpec> for PlayMode {
    fn from(spec: PlayModeSpec) -> Self {
        match spec {
            PlayModeSpec::Pattern => Self::Pattern,
            PlayModeSpec::Song => Self::Song,
        }
    }
}

impl From<PlayMode> for PlayModeSpec {
    fn from(mode: PlayMode) -> Self {
        match mode {
            PlayMode::Pattern => Self::Pattern,
            PlayMode::Song => Self::Song,
        }
    }
}

impl From<PanelKind> for PanelSpec {
    fn from(kind: PanelKind) -> Self {
        match kind {
            PanelKind::Playlist => Self::Playlist,
            PanelKind::ChannelRack => Self::ChannelRack,
            PanelKind::PianoRoll => Self::PianoRoll,
            PanelKind::Mixer => Self::Mixer,
            PanelKind::Browser => Self::Browser,
            PanelKind::AudioEditor => Self::AudioEditor,
            PanelKind::Performance => Self::Performance,
            PanelKind::PitchEditor => Self::PitchEditor,
        }
    }
}

impl From<PanelSpec> for PanelKind {
    fn from(spec: PanelSpec) -> Self {
        match spec {
            PanelSpec::Playlist => Self::Playlist,
            PanelSpec::ChannelRack => Self::ChannelRack,
            PanelSpec::PianoRoll => Self::PianoRoll,
            PanelSpec::Mixer => Self::Mixer,
            PanelSpec::Browser => Self::Browser,
            PanelSpec::AudioEditor => Self::AudioEditor,
            PanelSpec::Performance => Self::Performance,
            PanelSpec::PitchEditor => Self::PitchEditor,
        }
    }
}

impl From<ThemeChoice> for ThemeSpec {
    fn from(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::Dark => Self::Dark,
            ThemeChoice::Light => Self::Light,
            ThemeChoice::Classic => Self::Classic,
            ThemeChoice::Lagoon => Self::Lagoon,
            ThemeChoice::System => Self::System,
        }
    }
}

impl From<ThemeSpec> for ThemeChoice {
    fn from(spec: ThemeSpec) -> Self {
        match spec {
            ThemeSpec::Dark => Self::Dark,
            ThemeSpec::Light => Self::Light,
            ThemeSpec::Classic => Self::Classic,
            ThemeSpec::Lagoon => Self::Lagoon,
            ThemeSpec::System => Self::System,
        }
    }
}

impl From<BitDepthSpec> for BitDepth {
    fn from(spec: BitDepthSpec) -> Self {
        match spec {
            BitDepthSpec::Pcm16 => Self::Sixteen,
            BitDepthSpec::Pcm24 => Self::TwentyFour,
            BitDepthSpec::Float32 => Self::Float32,
        }
    }
}

impl From<LevelSpec> for LevelMode {
    fn from(spec: LevelSpec) -> Self {
        match spec {
            LevelSpec::Off => Self::Off,
            LevelSpec::Normalize { ceiling_dbfs } => Self::Normalize {
                ceiling_db: ceiling_dbfs,
            },
            LevelSpec::Loudness {
                lufs,
                true_peak_dbtp,
            } => Self::Loudness {
                lufs,
                true_peak_db: true_peak_dbtp,
            },
        }
    }
}

impl From<TailSpec> for TailMode {
    fn from(spec: TailSpec) -> Self {
        match spec {
            TailSpec::Leave => Self::Leave,
            TailSpec::Cut => Self::Cut,
            TailSpec::Wrap => Self::Wrap,
        }
    }
}

impl From<ProcessorKind> for ProcessorKindSpec {
    fn from(kind: ProcessorKind) -> Self {
        match kind {
            ProcessorKind::Instrument => Self::Instrument,
            ProcessorKind::Effect => Self::Effect,
        }
    }
}

impl From<ProcessorKindSpec> for ProcessorKind {
    fn from(spec: ProcessorKindSpec) -> Self {
        match spec {
            ProcessorKindSpec::Instrument => Self::Instrument,
            ProcessorKindSpec::Effect => Self::Effect,
        }
    }
}

impl From<ChopGridSpec> for ChopGrid {
    fn from(spec: ChopGridSpec) -> Self {
        match spec {
            ChopGridSpec::Bar => Self::Bar,
            ChopGridSpec::Beat => Self::Beat,
            ChopGridSpec::Step => Self::Step,
        }
    }
}

impl From<Option<ChannelIcon>> for ChannelIconSpec {
    fn from(icon: Option<ChannelIcon>) -> Self {
        match icon {
            Some(ChannelIcon::Keys) => Self::Keys,
            Some(ChannelIcon::Sample) => Self::Sample,
            Some(ChannelIcon::Drums) => Self::Drums,
            Some(ChannelIcon::Synth) => Self::Synth,
            Some(ChannelIcon::Voice) => Self::Voice,
            Some(ChannelIcon::Fx) => Self::Fx,
            Some(ChannelIcon::Steps) => Self::Steps,
            Some(ChannelIcon::Star) => Self::Star,
            None => Self::None,
        }
    }
}

impl From<ChannelIconSpec> for Option<ChannelIcon> {
    fn from(spec: ChannelIconSpec) -> Self {
        match spec {
            ChannelIconSpec::Keys => Some(ChannelIcon::Keys),
            ChannelIconSpec::Sample => Some(ChannelIcon::Sample),
            ChannelIconSpec::Drums => Some(ChannelIcon::Drums),
            ChannelIconSpec::Synth => Some(ChannelIcon::Synth),
            ChannelIconSpec::Voice => Some(ChannelIcon::Voice),
            ChannelIconSpec::Fx => Some(ChannelIcon::Fx),
            ChannelIconSpec::Steps => Some(ChannelIcon::Steps),
            ChannelIconSpec::Star => Some(ChannelIcon::Star),
            ChannelIconSpec::None => None,
        }
    }
}

impl From<TrackMode> for TrackModeSpec {
    fn from(mode: TrackMode) -> Self {
        match mode {
            TrackMode::Normal => Self::Normal,
            TrackMode::Audio => Self::Audio,
            TrackMode::Instrument => Self::Instrument,
        }
    }
}

impl From<TrackModeSpec> for TrackMode {
    fn from(spec: TrackModeSpec) -> Self {
        match spec {
            TrackModeSpec::Normal => Self::Normal,
            TrackModeSpec::Audio => Self::Audio,
            TrackModeSpec::Instrument => Self::Instrument,
        }
    }
}

impl From<BuiltinTemplateSpec> for BuiltinTemplate {
    fn from(spec: BuiltinTemplateSpec) -> Self {
        match spec {
            BuiltinTemplateSpec::Empty => Self::Empty,
            BuiltinTemplateSpec::Basic => Self::Basic,
            BuiltinTemplateSpec::Trap => Self::Trap,
            BuiltinTemplateSpec::House => Self::House,
            BuiltinTemplateSpec::HipHop => Self::HipHop,
        }
    }
}

impl From<BuiltinTemplate> for BuiltinTemplateSpec {
    fn from(template: BuiltinTemplate) -> Self {
        match template {
            BuiltinTemplate::Empty => Self::Empty,
            BuiltinTemplate::Basic => Self::Basic,
            BuiltinTemplate::Trap => Self::Trap,
            BuiltinTemplate::House => Self::House,
            BuiltinTemplate::HipHop => Self::HipHop,
        }
    }
}

impl From<SampleTargetSpec> for SampleTarget {
    fn from(spec: SampleTargetSpec) -> Self {
        match spec {
            SampleTargetSpec::Clip(clip) => Self::Clip(clip),
            SampleTargetSpec::Channel(channel) => Self::Channel(channel),
        }
    }
}

impl From<FadeCurve> for FadeCurveSpec {
    fn from(curve: FadeCurve) -> Self {
        match curve {
            FadeCurve::Linear => Self::Linear,
            FadeCurve::EqualPower => Self::EqualPower,
            FadeCurve::Exponential => Self::Exponential,
            FadeCurve::Logarithmic => Self::Logarithmic,
            FadeCurve::SCurve => Self::SCurve,
        }
    }
}

impl From<FadeCurveSpec> for FadeCurve {
    fn from(spec: FadeCurveSpec) -> Self {
        match spec {
            FadeCurveSpec::Linear => Self::Linear,
            FadeCurveSpec::EqualPower => Self::EqualPower,
            FadeCurveSpec::Exponential => Self::Exponential,
            FadeCurveSpec::Logarithmic => Self::Logarithmic,
            FadeCurveSpec::SCurve => Self::SCurve,
        }
    }
}

impl From<StretchMode> for StretchModeSpec {
    fn from(mode: StretchMode) -> Self {
        match mode {
            StretchMode::KeepPitch => Self::KeepPitch,
            StretchMode::Resample => Self::Resample,
        }
    }
}

impl From<StretchModeSpec> for StretchMode {
    fn from(spec: StretchModeSpec) -> Self {
        match spec {
            StretchModeSpec::KeepPitch => Self::KeepPitch,
            StretchModeSpec::Resample => Self::Resample,
        }
    }
}

impl From<ClipStretch> for ClipStretchSpec {
    fn from(stretch: ClipStretch) -> Self {
        match stretch {
            ClipStretch::Off => Self::Off,
            ClipStretch::Ratio { ppm } => Self::Ratio {
                ratio: f64::from(ppm) / f64::from(STRETCH_UNITY_PPM),
            },
            ClipStretch::Tempo { source_bpm_milli } => Self::Tempo {
                source_bpm: f64::from(source_bpm_milli) / SOURCE_BPM_SCALE,
            },
        }
    }
}
