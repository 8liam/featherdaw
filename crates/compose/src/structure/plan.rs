//! Laying a genre template out on the timeline.

use studio_core::time::{TimeSignature, bar_to_tick};

use crate::genre::{Genre, genre_profile};

use super::config::*;
use super::types::{Section, SongPlan};

fn template(genre: Genre) -> &'static [Template] {
    match genre {
        Genre::Pop | Genre::Rnb | Genre::Lofi => SONG,
        Genre::Trap | Genre::Drill => BEAT,
        Genre::House | Genre::Dnb => CLUB,
        Genre::Techno => TECHNO,
        Genre::Cinematic => SCORE,
        Genre::Ambient => DRIFT,
    }
}

/// The genre's arrangement, with clip ticks for the project's time signature.
pub fn song_plan(genre: Genre, signature: TimeSignature) -> SongPlan {
    let mut start_bar = 0;
    let sections = template(genre)
        .iter()
        .map(|(kind, bars, energy_start, energy_end, elements)| {
            let section = Section {
                kind: *kind,
                start_bar,
                bars: *bars,
                start: bar_to_tick(u64::from(start_bar), signature),
                length: bar_to_tick(u64::from(*bars), signature),
                energy_start: *energy_start,
                energy_end: *energy_end,
                elements: elements.to_vec(),
            };
            start_bar += bars;
            section
        })
        .collect();
    SongPlan {
        genre,
        bpm: genre_profile(genre).bpm_default,
        total_bars: start_bar,
        sections,
    }
}
