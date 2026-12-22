//! `set_pitch_correction`: key, scale, notes, retune speed, MIDI target
//! mode and the rest of a pitch corrector in one undo step, by name.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_control::{CatalogQuery, Command, ParamView, ProcessorOwner, RequestPayload, Response};
use studio_core::EffectSlotId;

use super::registry::{Effect, ToolRegistry, ToolResult};
use crate::backend::Studio;
use crate::config::{
    PITCH_CLASS_NAMES, PITCH_CORRECTION_UNDO_LABEL, PITCH_CUSTOM_SCALE, PITCH_FLAT_NAMES,
    PITCH_FORMANTS_PARAM, PITCH_HUMANIZE_PARAM, PITCH_KEY_PARAM, PITCH_LOW_LATENCY_PARAM,
    PITCH_MIX_PARAM, PITCH_NO_NOTE_PARAM, PITCH_NOTE_PREFIX, PITCH_RANGE_PARAM, PITCH_SCALE_PARAM,
    PITCH_SPEED_PARAM, PITCH_TARGET_PARAM,
};
use crate::error::ToolError;

/// Arguments of `set_pitch_correction`. Omitted fields keep their value.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PitchCorrectionArgs {
    /// Effect slot of an openstudio.pitch_corrector, from add_effect.
    pub slot: u64,
    /// Key root: C, C#, Db ... B.
    #[serde(default)]
    pub key: Option<String>,
    /// A Scale choice from get_processor_params, such as major or dorian.
    #[serde(default)]
    pub scale: Option<String>,
    /// Allowed notes, such as ["C", "Eb"]: the custom scale.
    #[serde(default)]
    pub notes: Option<Vec<String>>,
    /// Retune ms, 0 (robotic) to 500 (natural).
    #[serde(default)]
    pub retune_ms: Option<f64>,
    /// Vibrato kept, 0 to 1.
    #[serde(default)]
    pub humanize: Option<f64>,
    /// Keep formants.
    #[serde(default)]
    pub keep_formants: Option<bool>,
    /// Under 10 ms, for live monitoring.
    #[serde(default)]
    pub low_latency: Option<bool>,
    /// wide, bass, tenor, alto or soprano.
    #[serde(default)]
    pub range: Option<String>,
    /// Wet, 0 to 1.
    #[serde(default)]
    pub mix: Option<f64>,
    /// scale, or midi: pull to the newest note held on a channel whose
    /// note_target is this track.
    #[serde(default)]
    pub target: Option<String>,
    /// In midi mode with no note held: scale, or pass_through.
    #[serde(default)]
    pub no_note: Option<String>,
}

/// The sharp name of a pitch class written `name`, ignoring case.
fn pitch_class(name: &str) -> Result<&'static str, ToolError> {
    let wanted = name.trim();
    let sharp = PITCH_FLAT_NAMES
        .iter()
        .find(|(flat, _)| flat.eq_ignore_ascii_case(wanted))
        .map_or(wanted, |(_, sharp)| *sharp);
    PITCH_CLASS_NAMES
        .iter()
        .find(|class| class.eq_ignore_ascii_case(sharp))
        .copied()
        .ok_or_else(|| {
            ToolError::Arguments(format!(
                "\"{name}\" is not a note; use one of {}",
                PITCH_CLASS_NAMES.join(", ")
            ))
        })
}

/// The parameters of the slot, checked to be a pitch corrector's.
fn corrector_params(
    studio: &mut Studio,
    owner: ProcessorOwner,
) -> Result<Vec<ParamView>, ToolError> {
    let read = CatalogQuery::OwnerParams { owner };
    let Response::Params { params } = studio.request(RequestPayload::Catalog(read))? else {
        return Err(ToolError::Unexpected("no parameter list".into()));
    };
    let note = format!("{PITCH_NOTE_PREFIX}{}", PITCH_CLASS_NAMES[0]);
    let has = |name: &str| params.iter().any(|param| param.name == name);
    if !(has(PITCH_KEY_PARAM) && has(PITCH_SCALE_PARAM) && has(&note)) {
        return Err(ToolError::Arguments(
            "that slot is not an openstudio.pitch_corrector".into(),
        ));
    }
    Ok(params)
}

/// Builds one parameter command at a time against the slot's parameters.
struct Setter<'a> {
    owner: ProcessorOwner,
    params: &'a [ParamView],
    commands: Vec<Command>,
}

impl Setter<'_> {
    fn param(&self, name: &str) -> Result<&ParamView, ToolError> {
        self.params
            .iter()
            .find(|param| param.name == name)
            .ok_or_else(|| ToolError::Unexpected(format!("no {name} parameter")))
    }

    fn number(&mut self, name: &str, value: f64) -> Result<(), ToolError> {
        let view = self.param(name)?;
        if !(view.min..=view.max).contains(&value) {
            return Err(ToolError::Arguments(format!(
                "{name} takes {} to {}, not {value}",
                view.min, view.max
            )));
        }
        let id = view.id;
        self.push(id, value);
        Ok(())
    }

    fn switch(&mut self, name: &str, on: bool) -> Result<(), ToolError> {
        let id = self.param(name)?.id;
        self.push(id, f64::from(u8::from(on)));
        Ok(())
    }

    fn label(&mut self, name: &str, label: &str) -> Result<(), ToolError> {
        let view = self.param(name)?;
        let wanted = label.trim();
        let index = view
            .choices
            .iter()
            .position(|choice| choice.eq_ignore_ascii_case(wanted))
            .ok_or_else(|| {
                ToolError::Arguments(format!(
                    "{name} has no choice \"{label}\"; choices: {}",
                    view.choices.join(", ")
                ))
            })?;
        let (id, value) = (view.id, view.min + index as f64);
        self.push(id, value);
        Ok(())
    }

    fn push(&mut self, param: u32, value: f64) {
        self.commands.push(Command::SetProcessorParam {
            owner: self.owner,
            param,
            value: Some(value),
        });
    }
}

fn set_pitch_correction(studio: &mut Studio, args: PitchCorrectionArgs) -> ToolResult {
    let owner = ProcessorOwner::Effect {
        slot: EffectSlotId(args.slot),
    };
    let params = corrector_params(studio, owner)?;
    let mut setter = Setter {
        owner,
        params: &params,
        commands: Vec::new(),
    };
    if let Some(key) = &args.key {
        setter.label(PITCH_KEY_PARAM, pitch_class(key)?)?;
    }
    if let Some(scale) = &args.scale {
        setter.label(PITCH_SCALE_PARAM, scale)?;
    }
    if let Some(notes) = &args.notes {
        let wanted = notes
            .iter()
            .map(|note| pitch_class(note))
            .collect::<Result<Vec<_>, _>>()?;
        setter.label(PITCH_SCALE_PARAM, PITCH_CUSTOM_SCALE)?;
        for class in PITCH_CLASS_NAMES {
            setter.switch(
                &format!("{PITCH_NOTE_PREFIX}{class}"),
                wanted.contains(&class),
            )?;
        }
    }
    if let Some(ms) = args.retune_ms {
        setter.number(PITCH_SPEED_PARAM, ms)?;
    }
    if let Some(share) = args.humanize {
        setter.number(PITCH_HUMANIZE_PARAM, share)?;
    }
    if let Some(on) = args.keep_formants {
        setter.switch(PITCH_FORMANTS_PARAM, on)?;
    }
    if let Some(on) = args.low_latency {
        setter.switch(PITCH_LOW_LATENCY_PARAM, on)?;
    }
    if let Some(range) = &args.range {
        setter.label(PITCH_RANGE_PARAM, range)?;
    }
    if let Some(share) = args.mix {
        setter.number(PITCH_MIX_PARAM, share)?;
    }
    if let Some(target) = &args.target {
        setter.label(PITCH_TARGET_PARAM, target)?;
    }
    if let Some(fallback) = &args.no_note {
        setter.label(PITCH_NO_NOTE_PARAM, &fallback.replace('_', " "))?;
    }
    if setter.commands.is_empty() {
        return Err(ToolError::Arguments("nothing to set".into()));
    }
    let payload = RequestPayload::Batch {
        label: Some(PITCH_CORRECTION_UNDO_LABEL.into()),
        commands: setter.commands,
    };
    studio.request(payload)?;
    let read = CatalogQuery::OwnerParams { owner };
    Ok(serde_json::to_value(
        studio.request(RequestPayload::Catalog(read))?,
    )?)
}

/// Registers the vocal tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.add::<PitchCorrectionArgs, _>(
        "set_pitch_correction",
        "Set an openstudio.pitch_corrector slot by name: key, scale or custom notes, retune, \
         humanize, formants, low latency, range, mix, target (scale or midi: follow the notes of \
         an instrument channel whose set_channel note_target is this track) and no_note (scale or \
         pass_through, used in midi mode while no note is held). Omitted fields keep their value. \
         Returns its parameters.",
        Effect::Edit,
        set_pitch_correction,
    );
}
