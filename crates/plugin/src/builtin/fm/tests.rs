use super::Fm;
use crate::Event;
use crate::builtin::instrument::{Fast, Libm};
use crate::builtin::probe::{assert_matches_old, frames, off, on};

/// Low, middle and high notes, overlapping and released, so the envelopes
/// and the fade near Nyquist are all heard.
fn phrase() -> Vec<Event> {
    [24, 48, 60, 67, 76, 96, 108]
        .into_iter()
        .enumerate()
        .flat_map(|(index, key)| {
            let start = frames(0.15 * index as f64);
            [on(key, start), off(key, start + frames(0.6))]
        })
        .collect()
}

#[test]
fn the_fast_sines_sound_as_the_libm_ones_did() {
    assert_matches_old(
        &mut Fm::<Libm>::new(),
        &mut Fm::<Fast>::new(),
        frames(2.5),
        &phrase(),
    );
}
