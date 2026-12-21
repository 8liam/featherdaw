//! Reading the saved settings of the FL plugins that have a FeatherDAW
//! stand-in, as values of the stand-in's parameters.

use super::config::{MS_PER_SECOND, SOUNDFONT_EXTENSION};
use super::plugin_config::*;

/// What a plugin's saved state gave.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Decoded {
    /// Values for the stand-in, by parameter name, in its own units.
    Read {
        values: Vec<(String, f64)>,
        /// What the state holds that the stand-in does not take.
        skipped: Option<&'static str>,
    },
    /// A plugin FeatherDAW knows, but the state is not in a layout it reads.
    Unreadable,
    /// A plugin whose state layout is not known.
    Undocumented,
}

/// The settings in `data`, the saved state of FL plugin `plugin`. `bpm` is
/// the song tempo, for tempo-synced times.
pub(crate) fn decode(plugin: &str, data: &[u8], bpm: f64) -> Decoded {
    let is = |name: &str| plugin.eq_ignore_ascii_case(name);
    let read = if is(THREE_OSC) {
        three_osc(data)
    } else if is(PARAMETRIC_EQ_2) {
        parametric_eq(data, EQ2_FIRST, true)
    } else if is(PARAMETRIC_EQ) {
        parametric_eq(data, EQ1_FIRST, false)
    } else if is(REEVERB_2) {
        reeverb(data)
    } else if is(DELAY_3) {
        delay(data, bpm)
    } else if is(LIMITER) {
        limiter(data)
    } else if is(SOFT_CLIPPER) {
        soft_clipper(data)
    } else if is(FAST_DIST) {
        fast_dist(data)
    } else if is(SOUNDGOODIZER) {
        soundgoodizer(data)
    } else {
        return Decoded::Undocumented;
    };
    read.unwrap_or(Decoded::Unreadable)
}

/// The first `count` fields, or `None` when the state is shorter.
fn fields(data: &[u8], count: usize) -> Option<Vec<i32>> {
    let bytes = data.get(..count.checked_mul(FIELD_SIZE)?)?;
    Some(
        bytes
            .as_chunks::<FIELD_SIZE>()
            .0
            .iter()
            .map(|field| i32::from_le_bytes(*field))
            .collect(),
    )
}

/// The `.sf2` path in FL SoundFont player state `data`: the first string,
/// a length byte then the text, that ends in the SoundFont extension.
pub(crate) fn soundfont_path(data: &[u8]) -> Option<String> {
    (0..data.len()).find_map(|at| {
        let length = usize::from(*data.get(at)?);
        let text = data.get(at.checked_add(1)?..at.checked_add(1 + length)?)?;
        let text: String = text.iter().map(|byte| char::from(*byte)).collect();
        let is_sf2 = text.len() > SOUNDFONT_EXTENSION.len()
            && text
                .get(text.len() - SOUNDFONT_EXTENSION.len()..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case(SOUNDFONT_EXTENSION));
        is_sf2.then_some(text)
    })
}

/// The automatable parameter `index` of FL plugin `plugin`, if its
/// automation carries over.
pub(crate) fn automated(plugin: &str, index: u16) -> Option<&'static AutomatedParam> {
    AUTOMATED_PARAMS
        .iter()
        .find(|param| param.index == index && param.plugin.eq_ignore_ascii_case(plugin))
}

impl AutomatedParam {
    /// The stand-in's value at automation level `level`, 0 to 1 over FL's
    /// range.
    pub(crate) fn plain(&self, level: f64) -> Option<f64> {
        let (low, high) = self.raw;
        let raw = low + level.clamp(0.0, 1.0) * (high - low);
        let value = match self.unit {
            RawUnit::Fraction { full } => raw / full,
            RawUnit::Decibels { unity, floor } => {
                let value = db(raw / unity);
                if value.is_finite() { value } else { floor }
            }
            RawUnit::Choice(choices) => *choices.get(raw.round() as usize)?,
        };
        value.is_finite().then_some(value)
    }
}

fn db(ratio: f64) -> f64 {
    DB_PER_DECADE * ratio.log10()
}

/// A level knob's amplitude: `(base^(v / full) - 1) / (base - 1)`.
fn level(value: i32, full: f64, base: f64) -> f64 {
    (base.powf(f64::from(value) / full) - 1.0) / (base - 1.0)
}

fn named(name: &str, value: f64) -> (String, f64) {
    (name.to_owned(), value)
}

fn three_osc(data: &[u8]) -> Option<Decoded> {
    let fields = fields(data, OSC_FIELDS)?;
    let mut values = Vec::new();
    for (index, osc) in OSC_LAYOUT.iter().enumerate() {
        let number = index + 1;
        let param = |suffix: &str| format!("Osc {number} {suffix}");
        let shape = fields[osc.shape];
        let wave = usize::try_from(shape)
            .ok()
            .and_then(|shape| OSC_SHAPES.get(shape).copied())?;
        let mix = osc
            .mix
            .map_or(OSC_MIX_FULL, |field| f64::from(fields[field]));
        values.push((param(OSC_WAVE), wave));
        values.push((param(OSC_COARSE), f64::from(fields[osc.coarse])));
        values.push((param(OSC_FINE), f64::from(fields[osc.fine])));
        values.push((param(OSC_LEVEL), OSC_LEVEL_FULL * mix / OSC_MIX_FULL));
        values.push((param(OSC_PAN), f64::from(fields[osc.pan]) / OSC_PAN_FULL));
    }
    Some(Decoded::Read {
        values,
        skipped: Some(OSC_SKIPPED),
    })
}

/// Parametric EQ 1 and 2 share their band layout. EQ 2 adds a version
/// field in front and a main level after the band orders.
fn parametric_eq(data: &[u8], first: usize, main: bool) -> Option<Decoded> {
    let span = if main { EQ2_SPAN } else { EQ1_SPAN };
    let fields = fields(data, first + span)?;
    let at = |offset: usize, band: usize| fields[first + offset + band];
    let mut values = Vec::new();
    for (band, name) in EQ_BAND_NAMES.iter().enumerate() {
        let param = |suffix: &str| format!("{name} {suffix}");
        let kind = at(EQ_TYPES, band);
        if !(EQ_TYPE_OFF..=EQ_TYPE_HIGH_SHELF).contains(&kind) {
            return None;
        }
        if kind == EQ_TYPE_OFF {
            values.push((param(EQ_ON_SUFFIX), TOGGLE_OFF));
            continue;
        }
        let choice = usize::try_from(kind - 1)
            .ok()
            .and_then(|index| EQ_TYPE_CHOICES.get(index).copied())?;
        let position = f64::from(at(EQ_FREQS, band)) / EQ_POSITION_FULL;
        let width = f64::from(at(EQ_WIDTHS, band)) / EQ_POSITION_FULL;
        let q = match kind {
            EQ_TYPE_LOW_PASS | EQ_TYPE_HIGH_PASS => EQ_CUT_Q,
            EQ_TYPE_LOW_SHELF | EQ_TYPE_HIGH_SHELF => EQ_SHELF_FIT / width,
            EQ_TYPE_BAND_PASS | EQ_TYPE_NOTCH | EQ_TYPE_PEAK => EQ_PEAK_FIT / width,
            _ => EQ_CUT_Q,
        };
        values.push((param(EQ_ON_SUFFIX), TOGGLE_ON));
        values.push((param(EQ_TYPE_SUFFIX), choice));
        values.push((
            param(EQ_FREQ_SUFFIX),
            EQ_FREQ_LOW * EQ_FREQ_SPAN.powf(position),
        ));
        values.push((
            param(EQ_GAIN_SUFFIX),
            f64::from(at(EQ_LEVELS, band)) / EQ_LEVEL_PER_DB,
        ));
        if q.is_finite() {
            values.push((param(EQ_Q_SUFFIX), q));
        }
    }
    if main {
        values.push(named(
            EQ_OUTPUT,
            f64::from(fields[first + EQ2_MAIN]) / EQ_LEVEL_PER_DB,
        ));
    }
    Some(Decoded::Read {
        values,
        skipped: Some(if main { EQ_SKIPPED } else { EQ1_SKIPPED }),
    })
}

fn reeverb(data: &[u8]) -> Option<Decoded> {
    let fields = fields(data, REVERB_FIELDS)?;
    if !REVERB_VERSIONS.contains(&fields[0]) {
        return None;
    }
    let field = |index: usize| f64::from(fields[index]);
    let gain = |index: usize| level(fields[index], REVERB_LEVEL_FULL, REVERB_LEVEL_BASE);
    let mut values = vec![
        named(REVERB_SIZE_PARAM, field(REVERB_ROOM) / REVERB_ROOM_FULL),
        named(
            REVERB_DECAY_PARAM,
            field(REVERB_DECAY) / REVERB_DECAY_PER_SECOND * MS_PER_SECOND,
        ),
        named(
            REVERB_DIFFUSION_PARAM,
            field(REVERB_DIFFUSION) / REVERB_DIFFUSION_FULL * REVERB_DIFFUSION_MAX,
        ),
        named(
            REVERB_MOD_DEPTH_PARAM,
            field(REVERB_MOD_DEPTH) / REVERB_MOD_FULL,
        ),
        named(REVERB_EARLY_PARAM, gain(REVERB_EARLY)),
    ];
    let (low, high) = REVERB_DAMPING_RANGE;
    values.push(named(
        REVERB_DAMPING_PARAM,
        1.0 - (field(REVERB_DAMPING) - low) / (high - low),
    ));
    let merge = field(REVERB_SEPARATION).max(0.0) / REVERB_SEPARATION_FULL;
    values.push(named(REVERB_WIDTH_PARAM, 1.0 - merge));
    let (wet, dry) = (gain(REVERB_WET), gain(REVERB_DRY));
    if wet + dry > 0.0 {
        values.push(named(REVERB_MIX_PARAM, wet / (wet + dry)));
    }
    if data.get(REVERB_TEMPO_BYTE).copied().unwrap_or(0) == 0 {
        values.push(named(
            REVERB_PREDELAY_PARAM,
            field(REVERB_PREDELAY) / REVERB_PREDELAY_PER_SECOND * MS_PER_SECOND,
        ));
    }
    Some(Decoded::Read {
        values,
        skipped: Some(REVERB_SKIPPED),
    })
}

/// Delay 3's free time, in seconds, at position `x` of 0 to 1.
fn delay_seconds(x: f64) -> f64 {
    let [scale, lift, floor, stretch, span, least] = DELAY_CURVE;
    let u = x * scale + lift;
    ((u * u * u - floor) * stretch) * span + least
}

fn delay(data: &[u8], bpm: f64) -> Option<Decoded> {
    let fields = fields(data, DELAY_FIELDS)?;
    if fields[0] > DELAY_VERSION_MAX {
        return None;
    }
    let field = |index: usize| f64::from(fields[index]);
    let (low, high) = DELAY_TIME_RANGE;
    let time = field(DELAY_TIME).clamp(low, high);
    let seconds = if fields[DELAY_SYNC] != 0 {
        time / DELAY_STEPS_PER_BEAT * SECONDS_PER_MINUTE / bpm
    } else {
        delay_seconds((time - low) / (high - low))
    };
    let wet = field(DELAY_WET) / DELAY_LEVEL_FULL;
    let dry = field(DELAY_DRY) / DELAY_LEVEL_FULL;
    let mut values = vec![
        named(DELAY_TIME_PARAM, seconds * MS_PER_SECOND),
        named(
            DELAY_FEEDBACK_PARAM,
            (field(DELAY_FEEDBACK) / DELAY_LEVEL_FULL).min(DELAY_FEEDBACK_MAX),
        ),
        named(
            DELAY_PING_PONG_PARAM,
            if fields[DELAY_TYPE] == DELAY_TYPE_PING_PONG {
                TOGGLE_ON
            } else {
                TOGGLE_OFF
            },
        ),
    ];
    if wet + dry > 0.0 {
        values.push(named(DELAY_MIX_PARAM, wet / (wet + dry)));
    }
    Some(Decoded::Read {
        values,
        skipped: Some(DELAY_SKIPPED),
    })
}

/// A limiter time knob in milliseconds.
fn limiter_ms(value: i32) -> f64 {
    (LIMITER_TIME_BASE.powf(f64::from(value) / LIMITER_TIME_FULL) - 1.0) * LIMITER_TIME_SCALE_MS
}

fn limiter(data: &[u8]) -> Option<Decoded> {
    let fields = fields(data, LIMITER_FIELDS)?;
    let gain = level(fields[LIMITER_GAIN], LIMITER_LEVEL_FULL, LIMITER_GAIN_BASE);
    let ceiling = level(
        fields[LIMITER_CEILING],
        LIMITER_LEVEL_FULL,
        LIMITER_CEILING_BASE,
    );
    Some(Decoded::Read {
        values: vec![
            named(LIMITER_GAIN_PARAM, db(gain)),
            named(LIMITER_CEILING_PARAM, db(ceiling)),
            named(LIMITER_LOOKAHEAD_PARAM, limiter_ms(fields[LIMITER_ATTACK])),
            named(LIMITER_RELEASE_PARAM, limiter_ms(fields[LIMITER_RELEASE])),
        ],
        skipped: Some(LIMITER_SKIPPED),
    })
}

fn soft_clipper(data: &[u8]) -> Option<Decoded> {
    let [threshold, post] = fields(data, CLIPPER_FIELDS)?[..] else {
        return None;
    };
    let output = db(f64::from(post) / CLIPPER_UNITY);
    Some(Decoded::Read {
        values: vec![
            named(
                CLIPPER_THRESHOLD_PARAM,
                db(f64::from(threshold) / CLIPPER_UNITY),
            ),
            named(
                CLIPPER_OUTPUT_PARAM,
                if output.is_finite() {
                    output
                } else {
                    CLIPPER_OUTPUT_FLOOR_DB
                },
            ),
        ],
        skipped: None,
    })
}

fn fast_dist(data: &[u8]) -> Option<Decoded> {
    let [pre, threshold, kind, mix, post] = fields(data, FAST_DIST_FIELDS)?[..] else {
        return None;
    };
    let shape = usize::try_from(kind)
        .ok()
        .and_then(|kind| FAST_DIST_SHAPES.get(kind).copied())?;
    let threshold = f64::from(threshold.max(1)) / FAST_DIST_THRESHOLD_FULL;
    let drive = db(f64::from(pre) / FAST_DIST_PRE_UNITY / threshold);
    let output = db(f64::from(post) / FAST_DIST_LEVEL_FULL);
    Some(Decoded::Read {
        values: vec![
            named(DIST_SHAPE_PARAM, shape),
            named(
                DIST_DRIVE_PARAM,
                if drive.is_finite() { drive } else { 0.0 },
            ),
            named(
                DIST_OUTPUT_PARAM,
                if output.is_finite() {
                    output
                } else {
                    FAST_DIST_OUTPUT_FLOOR_DB
                },
            ),
            named(DIST_MIX_PARAM, f64::from(mix) / FAST_DIST_LEVEL_FULL),
        ],
        skipped: None,
    })
}

fn soundgoodizer(data: &[u8]) -> Option<Decoded> {
    let fields = fields(data, SOUNDGOODIZER_FIELDS)?;
    let mode = usize::try_from(fields[SOUNDGOODIZER_MODE])
        .ok()
        .filter(|mode| *mode < SOUNDGOODIZER_MODES)?;
    let amount = f64::from(fields[SOUNDGOODIZER_AMOUNT]) / SOUNDGOODIZER_AMOUNT_FULL;
    Some(Decoded::Read {
        values: vec![
            named(MAXIMIZER_STYLE_PARAM, mode as f64),
            named(MAXIMIZER_AMOUNT_PARAM, amount.clamp(0.0, 1.0)),
        ],
        skipped: None,
    })
}
