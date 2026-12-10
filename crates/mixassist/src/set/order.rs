//! Track ordering. Pure functions over tempo, key and energy.

use crate::camelot::Camelot;
use crate::config::order::{
    COMBINED_BPM_WEIGHT, COMBINED_ENERGY_DROP_WEIGHT, EXACT_MAX_TRACKS, HARMONIC_BPM_WEIGHT,
    KEY_WEIGHT, UNKNOWN_KEY_DISTANCE,
};
use crate::types::OrderStrategy;

/// What ordering looks at for one track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrderItem {
    /// Folded tempo.
    pub bpm: f32,
    /// Key on the wheel, when known.
    pub camelot: Option<Camelot>,
    /// Loudness plus a tempo bonus, in dB.
    pub energy: f32,
}

/// Indices into `items` in play order.
pub fn order_indices(items: &[OrderItem], strategy: OrderStrategy) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..items.len()).collect();
    match strategy {
        OrderStrategy::AsGiven => indices,
        OrderStrategy::BpmAscending => {
            indices.sort_by(|a, b| items[*a].bpm.total_cmp(&items[*b].bpm));
            indices
        }
        OrderStrategy::EnergyRising => {
            indices.sort_by(|a, b| items[*a].energy.total_cmp(&items[*b].energy));
            indices
        }
        OrderStrategy::Harmonic => best_path(items, harmonic_cost),
        OrderStrategy::Combined => best_path(items, combined_cost),
    }
}

/// Wheel steps between two tracks, or the unknown-key distance.
pub fn key_distance(a: &OrderItem, b: &OrderItem) -> u8 {
    match (a.camelot, b.camelot) {
        (Some(a), Some(b)) => a.distance(b),
        _ => UNKNOWN_KEY_DISTANCE,
    }
}

/// Tempo difference in percent of the outgoing tempo.
pub fn bpm_diff_pct(from: f32, to: f32) -> f32 {
    if from <= 0.0 {
        return 0.0;
    }
    (to - from).abs() / from * 100.0
}

fn harmonic_cost(from: &OrderItem, to: &OrderItem) -> f32 {
    f32::from(key_distance(from, to)) * KEY_WEIGHT
        + bpm_diff_pct(from.bpm, to.bpm) * HARMONIC_BPM_WEIGHT
}

fn combined_cost(from: &OrderItem, to: &OrderItem) -> f32 {
    let drop = (from.energy - to.energy).max(0.0);
    f32::from(key_distance(from, to)) * KEY_WEIGHT
        + bpm_diff_pct(from.bpm, to.bpm) * COMBINED_BPM_WEIGHT
        + drop * COMBINED_ENERGY_DROP_WEIGHT
}

fn path_cost(items: &[OrderItem], path: &[usize], cost: fn(&OrderItem, &OrderItem) -> f32) -> f32 {
    path.windows(2)
        .map(|pair| cost(&items[pair[0]], &items[pair[1]]))
        .sum()
}

/// The cheapest order. Candidates are tried from slowest start first, so a
/// tie goes to the order that starts slower.
fn best_path(items: &[OrderItem], cost: fn(&OrderItem, &OrderItem) -> f32) -> Vec<usize> {
    let mut base: Vec<usize> = (0..items.len()).collect();
    base.sort_by(|a, b| items[*a].bpm.total_cmp(&items[*b].bpm));
    if items.len() <= EXACT_MAX_TRACKS {
        exact(items, &base, cost)
    } else {
        greedy(items, &base, cost)
    }
}

fn exact(
    items: &[OrderItem],
    base: &[usize],
    cost: fn(&OrderItem, &OrderItem) -> f32,
) -> Vec<usize> {
    let mut positions: Vec<usize> = (0..base.len()).collect();
    let mut best = base.to_vec();
    let mut best_cost = path_cost(items, &best, cost);
    while next_permutation(&mut positions) {
        let path: Vec<usize> = positions.iter().map(|position| base[*position]).collect();
        let total = path_cost(items, &path, cost);
        if total < best_cost {
            best_cost = total;
            best = path;
        }
    }
    best
}

fn greedy(
    items: &[OrderItem],
    base: &[usize],
    cost: fn(&OrderItem, &OrderItem) -> f32,
) -> Vec<usize> {
    let mut best: Option<(f32, Vec<usize>)> = None;
    for start in base {
        let mut path = vec![*start];
        let mut left: Vec<usize> = base.iter().copied().filter(|i| i != start).collect();
        while let Some(&last) = path.last() {
            let next = left
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    cost(&items[last], &items[*a.1]).total_cmp(&cost(&items[last], &items[*b.1]))
                })
                .map(|(position, _)| position);
            match next {
                Some(position) => path.push(left.remove(position)),
                None => break,
            }
        }
        let total = path_cost(items, &path, cost);
        if best
            .as_ref()
            .is_none_or(|(best_cost, _)| total < *best_cost)
        {
            best = Some((total, path));
        }
    }
    best.map_or_else(Vec::new, |(_, path)| path)
}

/// Rearranges into the next lexicographic permutation; false after the last.
fn next_permutation(values: &mut [usize]) -> bool {
    let Some(pivot) = values.windows(2).rposition(|pair| pair[0] < pair[1]) else {
        return false;
    };
    let Some(swap) = values.iter().rposition(|value| *value > values[pivot]) else {
        return false;
    };
    values.swap(pivot, swap);
    values[pivot + 1..].reverse();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(bpm: f32, number: u8, minor: bool, energy: f32) -> OrderItem {
        OrderItem {
            bpm,
            camelot: Some(Camelot { number, minor }),
            energy,
        }
    }

    #[test]
    fn simple_strategies_sort() {
        let items = [
            item(128.0, 10, false, -8.0),
            item(120.0, 8, false, -12.0),
            item(124.0, 9, false, -10.0),
        ];
        assert_eq!(order_indices(&items, OrderStrategy::AsGiven), [0, 1, 2]);
        assert_eq!(
            order_indices(&items, OrderStrategy::BpmAscending),
            [1, 2, 0]
        );
        assert_eq!(
            order_indices(&items, OrderStrategy::EnergyRising),
            [1, 2, 0]
        );
    }

    #[test]
    fn harmonic_walks_the_wheel() {
        // 2B, 8B, 9B, 3B: 8B-9B and 2B-3B are neighbours, 9B and 2B are 5 apart.
        let items = [
            item(126.0, 2, false, 0.0),
            item(120.0, 8, false, 0.0),
            item(122.0, 9, false, 0.0),
            item(128.0, 3, false, 0.0),
        ];
        let order = order_indices(&items, OrderStrategy::Harmonic);
        assert!(order == [1, 2, 0, 3] || order == [3, 0, 2, 1], "{order:?}");
    }

    #[test]
    fn combined_keeps_close_tempos_together() {
        let items = [
            item(120.0, 8, false, -10.0),
            item(150.0, 8, false, -10.0),
            item(121.0, 9, false, -10.0),
        ];
        let order = order_indices(&items, OrderStrategy::Combined);
        let at = |index| order.iter().position(|i| *i == index).unwrap_or(usize::MAX);
        assert_eq!(at(0).abs_diff(at(2)), 1, "{order:?}");
    }

    #[test]
    fn greedy_handles_long_sets() {
        let items: Vec<OrderItem> = (0..10)
            .map(|i| item(120.0 + i as f32, (i % 12) as u8 + 1, false, 0.0))
            .rev()
            .collect();
        let order = order_indices(&items, OrderStrategy::Harmonic);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..10).collect::<Vec<_>>());
        assert!(order[0] == 9 || order[0] == 0, "{order:?}");
    }
}
