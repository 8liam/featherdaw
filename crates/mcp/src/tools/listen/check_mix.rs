//! `check_mix`: renders the mix and every track alone, and says which parts
//! are heard, what covers them and what the master does to them.

use std::ops::Range;
use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use studio_analysis::scan::{GainDips, MixScan, Presence, gain_dips, presence};
use studio_compose::{Genre, genre_profile};
use studio_control::{
    PatternStatsView, ProjectInfo, RangeSpec, SectionStats, SongRenderer, TailSpec, isolate_track,
    stem_tracks,
};
use studio_core::{MixerTrackIndex, Project};
use studio_mixassist::{SoundClass, low_end_by_name};

use super::super::reference::check_audio_file;
use super::super::registry::{Effect, ToolRegistry, ToolResult};
use super::config::*;
use super::findings::Findings;
use super::heard::{Heard, round1, round2};
use super::named;
use super::view_audio::{BarsArg, FileArg, info, range_of, stats};
use crate::backend::Studio;
use crate::error::ToolError;

/// Arguments of `check_mix`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckMixArgs {
    /// Bars to check; defaults to the whole song. 8 to 16 bars of the
    /// fullest section are much faster.
    #[serde(default)]
    pub bars: Option<BarsArg>,
    /// Mixer tracks that carry the melody or voice; defaults to those named
    /// lead, melody, hook or vocal, else the loudest part that is no drum
    /// or bass.
    #[serde(default)]
    pub lead: Vec<u16>,
    /// A finished song to compare the balance with; pick a full section.
    #[serde(default)]
    pub reference: Option<FileArg>,
    /// Genre whose loudness the mix should reach (any genre_profile genre).
    #[serde(default)]
    pub genre: Option<Genre>,
}

/// What a track does in the mix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Kick,
    Bass,
    Drum,
    Lead,
    Music,
    /// Only returns effects of other tracks.
    Return,
}

/// One track heard alone.
struct Part {
    index: MixerTrackIndex,
    name: String,
    role: Role,
    volume: f32,
    lufs: Option<f32>,
    scan: MixScan,
}

/// Role of a track from its name, its channels' names and whether
/// `pattern_stats` counts those channels as drums.
fn role_of(project: &Project, stats: &PatternStatsView, index: MixerTrackIndex) -> Role {
    let strip = project
        .mixer_track(index)
        .map_or("", |track| track.name.as_str());
    let fed: Vec<_> = project
        .channels
        .iter()
        .filter(|channel| channel.mixer_track == index)
        .collect();
    let any = |words: &[&str]| {
        named(strip, words) || fed.iter().any(|channel| named(&channel.name, words))
    };
    let drum = fed.iter().any(|channel| {
        stats
            .sections
            .iter()
            .flat_map(|section| &section.elements)
            .any(|element| element.drum && element.channel == channel.id)
    });
    let low_end = fed
        .iter()
        .map(|channel| channel.name.as_str())
        .chain([strip])
        .find_map(low_end_by_name);
    if fed.is_empty() && named(strip, &RETURN_WORDS) {
        Role::Return
    } else if low_end == Some(SoundClass::Kick) {
        Role::Kick
    } else if low_end.is_some() {
        Role::Bass
    } else if drum {
        Role::Drum
    } else if any(&LEAD_WORDS) {
        Role::Lead
    } else {
        Role::Music
    }
}

/// Levels of a finished mix or a stretch of it.
#[derive(Debug, Clone, Copy)]
struct Balance {
    lufs: Option<f32>,
    peak_db: f32,
    crest_db: f32,
    /// Bands against the full level, in dB.
    bands: [f32; BANDS.len()],
    width_db: f32,
    low_width_db: f32,
    /// Harsh band over the body.
    harsh_db: f32,
}

fn balance(heard: &Heard, scan: &MixScan, frames: Range<usize>) -> Balance {
    let level = |low: f32, high: f32| scan.level_db(frames.clone(), low, high);
    let full = level(FULL.0, FULL.1);
    Balance {
        lufs: heard.lufs(),
        peak_db: heard.peak_db(),
        crest_db: heard.crest_db(),
        bands: BANDS.map(|(_, low, high)| level(low, high) - full),
        width_db: scan.width_db(frames.clone(), ABOVE_BASS_HZ, FULL.1),
        low_width_db: scan.width_db(frames.clone(), LOW_END.0, LOW_END.1),
        harsh_db: level(HARSH.0, HARSH.1) - level(BODY.0, BODY.1),
    }
}

impl Balance {
    fn view(&self) -> Value {
        let bands: Map<String, Value> = BANDS
            .iter()
            .zip(self.bands)
            .map(|((name, ..), level)| ((*name).to_owned(), json!(round1(level))))
            .collect();
        json!({
            "lufs": self.lufs.map(round1),
            "peak_dbfs": round1(self.peak_db),
            "crest_db": round1(self.crest_db),
            "bands_db": bands,
            "width_db": round1(self.width_db),
            "low_width_db": round1(self.low_width_db),
            "harsh_over_body_db": round1(self.harsh_db),
        })
    }
}

/// A named stretch in seconds of the render.
struct Section {
    name: String,
    start: f64,
    end: f64,
}

/// Seconds of a tick, read between the section bounds of `pattern_stats`,
/// which follow tempo automation.
fn seconds_at(sections: &[SectionStats], tick: u64, info: &ProjectInfo) -> f64 {
    let per_tick = 60.0 / info.tempo_bpm / f64::from(info.ppq);
    let holding = sections
        .iter()
        .find(|section| (section.start.0..=section.end.0).contains(&tick));
    match holding {
        Some(section) if section.end > section.start => {
            let share = (tick - section.start.0) as f64 / (section.end.0 - section.start.0) as f64;
            section.start_secs + share * (section.end_secs - section.start_secs)
        }
        _ => tick as f64 * per_tick,
    }
}

/// The song's sections inside the rendered range.
fn sections(stats: &PatternStatsView, info: &ProjectInfo, range: RangeSpec) -> Vec<Section> {
    let (first, last) = match range {
        RangeSpec::Ticks { start, end } => (start.0, end.0),
        _ => (0, info.song_length.0),
    };
    let zero = seconds_at(&stats.sections, first, info);
    stats
        .sections
        .iter()
        .filter(|section| section.start.0 < last && section.end.0 > first)
        .map(|section| {
            let (start, end) = (section.start.0.max(first), section.end.0.min(last));
            let bar = section.start.0 / info.ticks_per_bar.0.max(1) + 1;
            Section {
                name: section.name.clone().unwrap_or_else(|| format!("bar {bar}")),
                start: seconds_at(&stats.sections, start, info) - zero,
                end: seconds_at(&stats.sections, end, info) - zero,
            }
        })
        .collect()
}

/// The master's input: `project` with the master's effects off.
fn before_master(project: &Project) -> Project {
    let mut copy = project.clone();
    if let Some(master) = copy
        .mixer
        .tracks
        .get_mut(usize::from(MixerTrackIndex::MASTER.0))
    {
        master.effects_bypassed = true;
    }
    copy
}

fn db_to_gain(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Fader move that brings `over_rest_db` to `target_db`, as a new volume.
fn fader(part: &Part, change_db: f32) -> String {
    let change = change_db.clamp(-FADER_STEP_MAX_DB, FADER_STEP_MAX_DB);
    format!(
        "set_mixer_track {} volume {:.2} (now {:.2})",
        part.index.0,
        part.volume * db_to_gain(change),
        part.volume
    )
}

/// Everything rendered and measured.
struct Checked {
    mix: Balance,
    sections: Vec<(Section, Balance)>,
    parts: Vec<(Part, Option<Presence>, Vec<Option<Presence>>)>,
    dips: Option<GainDips>,
    /// How much of the kick's lows are heard over the bass, and whether the
    /// two play together.
    kick: Option<(String, String, f32)>,
    /// Whether the render covers every bar.
    whole_song: bool,
}

fn measure(
    project: &Project,
    stats: &PatternStatsView,
    renderer: &SongRenderer,
    sections: Vec<Section>,
    leads: &[u16],
) -> Result<Checked, ToolError> {
    let input = before_master(project);
    let tracks = stem_tracks(project);
    let alone: Vec<Project> = tracks
        .iter()
        .map(|index| isolate_track(&input, *index))
        .collect();
    let mut parts = Vec::new();
    // Each part is measured where it rendered, so only a few songs of audio
    // are held at once.
    let measured = renderer.render_each(&alone, |audio| {
        let alone = Heard::from(audio);
        (alone.lufs(), alone.scan())
    })?;
    let mut whole = renderer.render_each(&[project.clone(), input], Heard::from)?;
    let before = whole.pop().unwrap_or_default();
    let mix = whole.pop().unwrap_or_default();
    let dips = gain_dips(&before.mono(), &mix.mono(), LISTEN_RATE);
    drop(before);
    let mix_scan = mix.scan()?;
    let all = 0..mix_scan.len();
    for (index, (lufs, scan)) in tracks.into_iter().zip(measured) {
        let Some(strip) = project.mixer_track(index) else {
            continue;
        };
        let role = if leads.contains(&index.0) {
            Role::Lead
        } else {
            role_of(project, stats, index)
        };
        parts.push(Part {
            index,
            name: strip.name.clone(),
            role,
            volume: strip.volume,
            lufs,
            scan: scan?,
        });
    }
    // Returns and buses hold other tracks' sound again, so they are left
    // out of what a part is heard against.
    let direct = |part: &Part| {
        project
            .channels
            .iter()
            .any(|channel| channel.mixer_track == part.index)
    };
    if leads.is_empty() && !parts.iter().any(|part| part.role == Role::Lead) {
        let level = |part: &Part| part.scan.level_db(all.clone(), ABOVE_BASS_HZ, FULL.1);
        let loudest: Option<usize> = parts
            .iter()
            .enumerate()
            .filter(|(_, part)| part.role == Role::Music && direct(part))
            .max_by(|(_, a), (_, b)| level(a).total_cmp(&level(b)))
            .map(|(at, _)| at);
        if let Some(part) = loudest.and_then(|at| parts.get_mut(at)) {
            part.role = Role::Lead;
        }
    }
    let rest_of = |part: &Part| {
        let mut rest = MixScan::default();
        for other in parts.iter().filter(|other| other.index != part.index) {
            if direct(other) {
                rest.add(&other.scan);
            }
        }
        rest
    };
    let spans: Vec<Range<usize>> = sections
        .iter()
        .map(|section| mix_scan.frames(section.start, section.end))
        .collect();
    let heard: Vec<(Option<Presence>, Vec<Option<Presence>>)> = parts
        .iter()
        .map(|part| {
            let rest = rest_of(part);
            let low = match part.role {
                Role::Bass | Role::Kick => LOW_END.0,
                _ => ABOVE_BASS_HZ,
            };
            let over = |frames| presence(&part.scan, &rest, frames, low, HEARD_MARGIN_DB);
            (over(all.clone()), spans.iter().cloned().map(over).collect())
        })
        .collect();
    let find = |role: Role| parts.iter().find(|part| part.role == role);
    let kick = find(Role::Kick)
        .zip(find(Role::Bass))
        .and_then(|(kick, bass)| {
            let lows = kick.scan.keep(KICK_BASS.0, KICK_BASS.1);
            let under = bass.scan.keep(KICK_BASS.0, KICK_BASS.1);
            let over = presence(&lows, &under, all.clone(), 0.0, HEARD_MARGIN_DB)?;
            Some((kick.name.clone(), bass.name.clone(), over.heard))
        });
    let measured = sections
        .into_iter()
        .zip(spans)
        .map(|(section, frames)| {
            let part = mix.part(section.start, section.end);
            let balance = balance(&part, &mix_scan, frames);
            (section, balance)
        })
        .collect();
    Ok(Checked {
        mix: balance(&mix, &mix_scan, all),
        sections: measured,
        parts: parts
            .into_iter()
            .zip(heard)
            .map(|(part, (whole, each))| (part, whole, each))
            .collect(),
        dips,
        kick,
        whole_song: false,
    })
}

fn check_master(found: &mut Findings, checked: &Checked) {
    let mix = &checked.mix;
    if mix.peak_db > PEAK_MAX_DBFS {
        found.fix(
            "master",
            format!("peaks at {:.1} dBFS", mix.peak_db),
            "lower the master fader, or end the master chain in openstudio.limiter with its \
             ceiling at -1 dB",
        );
    }
    if let Some(dips) = checked.dips.filter(|dips| dips.dip_db > DIP_MAX_DB) {
        found.fix(
            "master",
            format!(
                "the master chain pulls the whole mix down {:.1} dB on the loudest hits, and the \
                 melody goes down with it",
                dips.dip_db
            ),
            "turn down the limiter's input gain or the kick and 808 faders until this is under \
             3 dB",
        );
    }
    if mix.crest_db < CREST_MIN_DB {
        found.check(
            "master",
            format!("crest is {:.1} dB, so hits barely stand out", mix.crest_db),
            "less limiting and saturation on the master",
        );
    }
    if mix.low_width_db > LOW_WIDTH_MAX_DB {
        found.fix(
            "master",
            format!(
                "the low end under 120 Hz is wide (side {:.1} dB against mid)",
                mix.low_width_db
            ),
            "find the bass or kick with width or chorus and set its stereo_separation to -1 \
             (mono), or cut its lows on the wide layer",
        );
    }
    if mix.width_db > WIDTH_MAX_DB {
        found.fix(
            "master",
            format!(
                "above 200 Hz the side is {:.1} dB against the mid, which vanishes on one speaker",
                mix.width_db
            ),
            "narrow the widest track (stereo_separation below 0) or check its phase",
        );
    } else if mix.width_db < WIDTH_MIN_DB {
        found.check(
            "master",
            format!("close to mono above 200 Hz (side {:.1} dB)", mix.width_db),
            "pan hats and percussion apart, double the pads, or add a stereo reverb send; keep \
             kick, 808 and lead in the middle",
        );
    }
    if mix.harsh_db > HARSH_MAX_DB {
        found.check(
            "master",
            format!(
                "2.5 to 6 kHz sits {:.1} dB against the body, which tires the ear",
                mix.harsh_db
            ),
            "look for the part with view_audio tracks, then a wide EQ cut of 2 to 4 dB there or \
             openstudio.deesser",
        );
    }
}

fn check_sections(found: &mut Findings, checked: &Checked) {
    for pair in checked.sections.windows(2) {
        let [(_, before), (section, after)] = pair else {
            continue;
        };
        let jump = after.harsh_db - before.harsh_db;
        if jump > HARSH_JUMP_DB && after.harsh_db > HARSH_MAX_DB - HARSH_JUMP_DB {
            found.check(
                section.name.clone(),
                format!("gets {jump:.1} dB brighter in 2.5 to 6 kHz than the section before"),
                "check risers, crashes and new leads there; a metallic riser is the usual cause",
            );
        }
    }
    let loudness: Vec<f32> = checked
        .sections
        .iter()
        .filter_map(|(_, balance)| balance.lufs)
        .collect();
    let low = loudness.iter().copied().fold(f32::MAX, f32::min);
    let high = loudness.iter().copied().fold(f32::MIN, f32::max);
    if loudness.len() >= SECTION_SPREAD_MIN_SECTIONS && high - low < SECTION_SPREAD_MIN_LU {
        found.check(
            "arrangement",
            format!(
                "every section sits within {:.1} LU, so nothing lifts",
                high - low
            ),
            "take the 808 or drums out of the intro and the bars before a hook, thin the verse",
        );
    }
}

fn check_parts(found: &mut Findings, checked: &Checked) {
    let bass = checked
        .parts
        .iter()
        .filter(|(part, ..)| matches!(part.role, Role::Kick | Role::Bass))
        .map(|(part, ..)| part.scan.level_db(0..part.scan.len(), LOW_END.0, LOW_END.1))
        .fold(f32::MIN, f32::max);
    let mut silent = Vec::new();
    for (part, whole, _) in &checked.parts {
        let place = format!("track {} {}", part.index.0, part.name);
        let Some(whole) = whole else {
            silent.push(place);
            continue;
        };
        let percent = whole.heard * 100.0;
        match part.role {
            Role::Lead if whole.heard < LEAD_HEARD_MIN => found.fix(
                place.clone(),
                format!(
                    "the lead is covered: {percent:.0} % of it is heard, {:.1} dB against \
                     everything else above 200 Hz",
                    whole.over_rest_db
                ),
                format!(
                    "{}, turn down what plays in its range, or cut that range from the pads",
                    fader(part, -whole.over_rest_db.min(-2.0))
                ),
            ),
            Role::Lead if whole.over_rest_db > LEAD_ALONE_DB => found.check(
                place.clone(),
                format!(
                    "the lead stands {:.1} dB over everything else, so it sounds alone",
                    whole.over_rest_db
                ),
                "add or raise a pad, counter line or texture in the middle; a full beat keeps \
                 the lead within about 6 dB of the rest",
            ),
            Role::Drum | Role::Music if whole.heard < PART_HEARD_MIN => found.check(
                place.clone(),
                format!("covered: {percent:.0} % of it is heard"),
                format!(
                    "{}, move it to a free octave, or delete it",
                    fader(part, FADER_STEP_MAX_DB)
                ),
            ),
            _ => {}
        }
        let rumble = part.scan.level_db(0..part.scan.len(), LOW_END.0, LOW_END.1) - bass;
        if matches!(part.role, Role::Lead | Role::Music | Role::Return) && rumble > RUMBLE_MAX_DB {
            found.check(
                place,
                format!("carries lows {rumble:.1} dB against the bass and kick"),
                "low cut it near 120 Hz with openstudio.eq unless it is meant to be the bass",
            );
        }
    }
    // Parts rest in most stretches; only the whole song makes silence odd.
    if checked.whole_song && !silent.is_empty() {
        found.check(
            silent.join(", "),
            "never sounds in the song".into(),
            "check its clips, mute and routing, or delete it",
        );
    }
    if let Some((kick, bass, heard)) = &checked.kick
        && *heard < KICK_HEARD_MIN
    {
        found.fix(
            format!("{kick} and {bass}"),
            format!(
                "only {:.0} % of the kick's low end is heard over the bass",
                heard * 100.0
            ),
            "duck the bass under the kick (set_mixer_send kick to bass with sidechain true plus \
             openstudio.ducker), shorten the kick, or tune the bass away from the kick's note",
        );
    }
}

fn check_loudness(found: &mut Findings, mix: &Balance, target: f32, whose: &str) {
    let Some(lufs) = mix.lufs else {
        return;
    };
    let off = lufs - target;
    if off.abs() > LOUDNESS_LIMIT_LU {
        found.check(
            "master",
            format!("{lufs:.1} LUFS, {off:+.1} LU from {whose}"),
            "move the faders of the loudest parts first, then the limiter; stop when the melody \
             starts to duck",
        );
    }
}

fn check_reference(found: &mut Findings, mix: &Balance, reference: &Balance) {
    for ((name, ..), (own, theirs)) in BANDS.iter().zip(mix.bands.iter().zip(reference.bands)) {
        let off = own - theirs;
        if off.abs() > BALANCE_LIMIT_DB {
            found.check(
                "master",
                format!("{name} is {off:+.1} dB against the reference"),
                "change the faders or sounds of the parts in that band before any master EQ",
            );
        }
    }
    let crest = mix.crest_db - reference.crest_db;
    if crest < -BALANCE_LIMIT_DB / 2.0 {
        found.fix(
            "master",
            format!("crest is {crest:+.1} dB against the reference, so it hits less"),
            "less limiting; match its section loudness, not more",
        );
    }
    if let Some(lufs) = reference.lufs {
        check_loudness(found, mix, lufs, "the reference");
    }
}

fn check_mix(studio: &mut Studio, args: CheckMixArgs) -> ToolResult {
    let info = info(studio)?;
    if info.clips == 0 {
        return Err(ToolError::Arguments(
            "the playlist has no clips, so there is nothing to hear".into(),
        ));
    }
    let reference = args.reference.map(read_reference).transpose()?;
    let range = range_of(args.bars, &info)?;
    let stats = stats(studio)?;
    let project = studio.project_copy()?;
    for lead in &args.lead {
        if project.mixer_track(MixerTrackIndex(*lead)).is_none() {
            return Err(ToolError::Arguments(format!("no mixer track {lead}")));
        }
    }
    let renderer = SongRenderer::new(
        &project,
        studio.registry(),
        LISTEN_RATE,
        range,
        TailSpec::Cut,
    )?;
    let sections = sections(&stats, &info, range);
    let mut checked = measure(&project, &stats, &renderer, sections, &args.lead)?;
    checked.whole_song = args.bars.is_none();
    let mut found = Findings::default();
    check_master(&mut found, &checked);
    check_parts(&mut found, &checked);
    check_sections(&mut found, &checked);
    match (&reference, args.genre) {
        (Some(reference), _) => check_reference(&mut found, &checked.mix, reference),
        (None, Some(genre)) => check_loudness(
            &mut found,
            &checked.mix,
            genre_profile(genre).mix.loudness_lufs,
            "the genre's target",
        ),
        (None, None) => {}
    }
    Ok(view(
        &checked,
        reference.as_ref(),
        found,
        renderer.skipped_samples,
    ))
}

fn read_reference(file: FileArg) -> Result<Balance, ToolError> {
    check_audio_file(&file.path)?;
    let heard =
        Heard::open(&file.path)?.part(file.start_secs, file.end_secs.unwrap_or(f64::INFINITY));
    if heard.left.is_empty() {
        return Err(ToolError::Arguments(format!(
            "the stretch of {} is empty",
            file.path.display()
        )));
    }
    let scan = heard.scan()?;
    Ok(balance(&heard, &scan, 0..scan.len()))
}

fn view(
    checked: &Checked,
    reference: Option<&Balance>,
    found: Findings,
    skipped: Vec<PathBuf>,
) -> Value {
    let tracks: Vec<Value> = checked
        .parts
        .iter()
        .map(|(part, whole, each)| {
            let in_sections: Map<String, Value> = checked
                .sections
                .iter()
                .zip(each)
                .filter_map(|((section, _), over)| {
                    Some((section.name.clone(), json!(round2(over.as_ref()?.heard))))
                })
                .collect();
            json!({
                "track": part.index.0,
                "name": part.name,
                "role": part.role,
                "lufs": part.lufs.map(round1),
                "heard": whole.map(|over| round2(over.heard)),
                "over_rest_db": whole.map(|over| round1(over.over_rest_db)),
                "heard_in_sections": in_sections,
            })
        })
        .collect();
    let sections: Vec<Value> = checked
        .sections
        .iter()
        .map(|(section, balance)| {
            let mut view = balance.view();
            view["name"] = json!(section.name);
            view
        })
        .collect();
    let mut result = json!({
        "findings": found.sorted(),
        "mix": checked.mix.view(),
        "master_dips_db": checked.dips.map(|dips| round1(dips.dip_db)),
        "tracks": tracks,
        "sections": sections,
    });
    if let Some(reference) = reference {
        result["reference"] = reference.view();
    }
    if !skipped.is_empty() {
        result["skipped_samples"] = json!(skipped);
    }
    result
}

pub(super) fn register(registry: &mut ToolRegistry) {
    registry.add::<CheckMixArgs, _>(
        "check_mix",
        "Judge the mix the way a listener would, and get fixes in order. Renders the mix and \
         each track alone, then reports per track how much of it is heard over the rest (0 to 1, \
         weighted like the ear), and for the mix: LUFS, crest, six bands, stereo width, how far \
         the master chain ducks everything on hits, kick against 808, and contrast between \
         sections. findings lists what to change, fix before check, each with a tool call to try. \
         Pass a reference song's full section to compare balance, or a genre for its loudness. \
         Run it on the fullest 8 bars after each change and on the whole song at the end. Roles \
         come from names, so name tracks and channels, or pass lead. Needs a saved project in \
         live mode.",
        Effect::Read,
        check_mix,
    );
}
