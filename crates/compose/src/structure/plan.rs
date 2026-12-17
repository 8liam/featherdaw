//! Laying a genre template out on the timeline.

use studio_core::time::{Tick, TimeSignature, bar_to_tick, step_to_tick};

use crate::genre::{Genre, genre_profile};

use super::config::*;
use super::types::{Element, Section, SectionKind, SectionMove, SongPlan};

fn template(genre: Genre) -> &'static [Template] {
    match genre {
        Genre::Pop | Genre::Rnb | Genre::Lofi => SONG,
        Genre::Trap | Genre::Drill | Genre::Plugg | Genre::Pluggnb => BEAT,
        Genre::House | Genre::Dnb => CLUB,
        Genre::Jerk | Genre::UkJerk => JERK,
        Genre::Rage => RAGE,
        Genre::JerseyClub => JERSEY,
        Genre::Techno => TECHNO,
        Genre::Cinematic => SCORE,
        Genre::Ambient => DRIFT,
    }
}

fn missing(from: &[Element], against: &[Element]) -> Vec<Element> {
    from.iter()
        .filter(|element| !against.contains(element))
        .copied()
        .collect()
}

/// Energy of each bar, ramping from a section's start to its end.
fn energy_curve(sections: &[Section]) -> Vec<f32> {
    sections
        .iter()
        .flat_map(|section| {
            let span = section.bars.saturating_sub(1).max(1) as f32;
            (0..section.bars).map(move |bar| {
                let t = bar as f32 / span;
                section.energy_start + (section.energy_end - section.energy_start) * t
            })
        })
        .collect()
}

/// The genre's arrangement, with clip ticks for the project's time signature.
/// Each section lists the parts that enter and leave, whether the drums fill
/// into the next section and whether a crash opens it; the plan carries the
/// energy of every bar.
pub fn song_plan(genre: Genre, signature: TimeSignature) -> SongPlan {
    let templates = template(genre);
    let mut start_bar = 0;
    let mut previous: &[Element] = &[];
    let mut sections: Vec<Section> = Vec::with_capacity(templates.len());
    for (index, template) in templates.iter().enumerate() {
        let Template {
            kind,
            bars,
            energy: (energy_start, energy_end),
            elements,
            bass,
            moves,
        } = template;
        let next_has_drums = templates
            .get(index + 1)
            .is_some_and(|next| next.elements.contains(&Element::Drums));
        let drums = elements.contains(&Element::Drums);
        let peak = matches!(kind, SectionKind::Chorus | SectionKind::Drop);
        sections.push(Section {
            kind: *kind,
            start_bar,
            bars: *bars,
            start: bar_to_tick(u64::from(start_bar), signature),
            length: bar_to_tick(u64::from(*bars), signature),
            energy_start: *energy_start,
            energy_end: *energy_end,
            elements: elements.to_vec(),
            entering: missing(elements, previous),
            exiting: missing(previous, elements),
            fill_at_end: drums && next_has_drums,
            crash_at_start: drums && (peak || (index > 0 && !previous.contains(&Element::Drums))),
            bass: *bass,
            moves: moves
                .iter()
                .map(|(kind, bar, step, steps)| {
                    let start = bar_to_tick(u64::from(start_bar + bar), signature).0
                        + step_to_tick(u64::from(*step)).0;
                    SectionMove {
                        kind: *kind,
                        bar: *bar,
                        step: *step,
                        steps: *steps,
                        start: Tick(start),
                        length: step_to_tick(u64::from(*steps)),
                    }
                })
                .collect(),
        });
        previous = elements;
        start_bar += bars;
    }
    SongPlan {
        genre,
        bpm: genre_profile(genre).bpm_default,
        total_bars: start_bar,
        energy: energy_curve(&sections),
        sections,
    }
}
