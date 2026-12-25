//! Work spread over the machine's cores.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// Threads that keep every core busy.
pub fn all_cores() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

/// Runs `work` on every item, up to `workers` at once, and returns the
/// results in the order of `items`. Blocks until all are done.
pub fn map<T: Sync, R: Send>(items: &[T], workers: usize, work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut results = Vec::with_capacity(items.len());
    for_each(items, workers, work, |_, result| results.push(result));
    results
}

/// `map` that hands each result to `done` on this thread as soon as it and
/// every one before it are ready, so `done` sees them in the order of `items`.
pub fn for_each<T: Sync, R: Send>(
    items: &[T],
    workers: usize,
    work: impl Fn(&T) -> R + Sync,
    mut done: impl FnMut(&T, R),
) {
    let workers = workers.min(items.len());
    if workers <= 1 {
        for item in items {
            done(item, work(item));
        }
        return;
    }
    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let sender = sender.clone();
            let (next, work) = (&next, &work);
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    if sender.send((index, work(item))).is_err() {
                        break;
                    }
                }
            });
        }
        // The loop below ends once every worker has dropped its sender.
        drop(sender);
        let mut early = BTreeMap::new();
        let mut waiting = items.iter().enumerate().peekable();
        for (index, result) in receiver {
            early.insert(index, result);
            while let Some((index, item)) = waiting.peek().copied()
                && let Some(result) = early.remove(&index)
            {
                done(item, result);
                waiting.next();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn results_keep_the_order_of_the_items() {
        let items: Vec<u64> = (0..40).collect();
        for workers in [0, 1, 4, 100] {
            // The first items take longest, so they finish out of order.
            let results = map(&items, workers, |item| {
                std::thread::sleep(Duration::from_micros((40 - item) * 20));
                item * 2
            });
            assert_eq!(
                results,
                items.iter().map(|item| item * 2).collect::<Vec<_>>()
            );
        }
        assert!(map(&[] as &[u64], 4, |item| *item).is_empty());
    }

    #[test]
    fn done_runs_here_with_the_item_of_each_result() {
        let here = std::thread::current().id();
        let mut seen = Vec::new();
        for_each(
            &[3, 1, 2],
            3,
            |item| item * 10,
            |item, result| {
                assert_eq!(std::thread::current().id(), here);
                seen.push((*item, result));
            },
        );
        assert_eq!(seen, [(3, 30), (1, 10), (2, 20)]);
    }
}
