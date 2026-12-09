//! A single-producer, single-consumer queue of parameter changes that never
//! locks or allocates after creation.

use rtrb::{Consumer, Producer, RingBuffer};
use studio_plugin::ParamChange;

use crate::config::PARAM_QUEUE_CAPACITY;

/// Sending end, used on the thread where the plugin reports changes.
pub struct ParamSender(Producer<ParamChange>);

/// Receiving end, drained on the UI thread.
pub struct ParamReceiver(Consumer<ParamChange>);

/// A new queue with room for `PARAM_QUEUE_CAPACITY` changes.
pub fn param_queue() -> (ParamSender, ParamReceiver) {
    let (producer, consumer) = RingBuffer::new(PARAM_QUEUE_CAPACITY);
    (ParamSender(producer), ParamReceiver(consumer))
}

impl ParamSender {
    /// Queues a change. Returns false, dropping it, when the queue is full.
    pub fn push(&mut self, change: ParamChange) -> bool {
        self.0.push(change).is_ok()
    }
}

impl ParamReceiver {
    /// Moves every queued change into `out`, oldest first.
    pub fn drain_into(&mut self, out: &mut Vec<ParamChange>) {
        while let Ok(change) = self.0.pop() {
            out.push(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_plugin::{ParamChangeKind, ParamId};

    use super::*;

    #[test]
    fn changes_arrive_in_order() {
        let (mut sender, mut receiver) = param_queue();
        for value in [0.1, 0.2] {
            assert!(sender.push(ParamChange {
                id: ParamId(3),
                value,
                kind: ParamChangeKind::Value,
            }));
        }
        let mut out = Vec::new();
        receiver.drain_into(&mut out);
        assert_eq!(out.iter().map(|c| c.value).collect::<Vec<_>>(), [0.1, 0.2]);
    }
}
