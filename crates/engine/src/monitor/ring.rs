//! `MonitorSource` over an `rtrb` ring of interleaved samples.

use studio_core::MonitorSource;

/// The input side: an input device callback pushes interleaved samples.
pub struct MonitorFeeder {
    producer: rtrb::Producer<f32>,
}

impl MonitorFeeder {
    /// Queues as many samples as fit; returns how many were queued. Never
    /// blocks or allocates.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        let count = samples.len().min(self.producer.slots());
        let Ok(mut chunk) = self.producer.write_chunk(count) else {
            return 0;
        };
        let (first, second) = chunk.as_mut_slices();
        let split = first.len();
        first.copy_from_slice(&samples[..split]);
        second.copy_from_slice(&samples[split..count]);
        chunk.commit_all();
        count
    }
}

/// The audio thread side, sent in `EngineCommand::SetMonitorInput`.
pub struct RingMonitor {
    consumer: rtrb::Consumer<f32>,
    channels: usize,
}

/// A ring holding `capacity` interleaved samples of `channels` channels.
pub fn monitor_ring(channels: usize, capacity: usize) -> (MonitorFeeder, RingMonitor) {
    let (producer, consumer) = rtrb::RingBuffer::new(capacity.max(1));
    (
        MonitorFeeder { producer },
        RingMonitor {
            consumer,
            channels: channels.max(1),
        },
    )
}

impl MonitorSource for RingMonitor {
    fn channels(&self) -> usize {
        self.channels
    }

    fn available(&self) -> usize {
        self.consumer.slots()
    }

    fn read(&mut self, out: &mut [f32]) -> usize {
        let count = out.len().min(self.consumer.slots());
        let Ok(chunk) = self.consumer.read_chunk(count) else {
            return 0;
        };
        let (first, second) = chunk.as_slices();
        out[..first.len()].copy_from_slice(first);
        out[first.len()..count].copy_from_slice(second);
        chunk.commit_all();
        count
    }

    fn skip(&mut self, count: usize) {
        let count = count.min(self.consumer.slots());
        if let Ok(chunk) = self.consumer.read_chunk(count) {
            chunk.commit_all();
        }
    }
}

/// The audio thread side of a print capture: a ring of interleaved stereo
/// samples, sent in `EngineCommand::SetPrintCapture`.
pub struct PrintFeeder {
    producer: rtrb::Producer<f32>,
}

impl studio_core::PrintSink for PrintFeeder {
    fn push(&mut self, samples: &[f32]) -> usize {
        let count = samples.len().min(self.producer.slots());
        let Ok(mut chunk) = self.producer.write_chunk(count) else {
            return 0;
        };
        let (first, second) = chunk.as_mut_slices();
        let split = first.len();
        first.copy_from_slice(&samples[..split]);
        second.copy_from_slice(&samples[split..count]);
        chunk.commit_all();
        count
    }
}

/// The reading side of a print capture, drained off the audio thread.
pub struct PrintReader {
    consumer: rtrb::Consumer<f32>,
}

impl PrintReader {
    /// Moves every waiting sample into `out`; returns how many moved.
    pub fn drain_into(&mut self, out: &mut Vec<f32>) -> usize {
        let count = self.consumer.slots();
        let Ok(chunk) = self.consumer.read_chunk(count) else {
            return 0;
        };
        let (first, second) = chunk.as_slices();
        out.extend_from_slice(first);
        out.extend_from_slice(second);
        chunk.commit_all();
        count
    }
}

/// A print ring holding `capacity` interleaved samples.
pub fn print_ring(capacity: usize) -> (PrintFeeder, PrintReader) {
    let (producer, consumer) = rtrb::RingBuffer::new(capacity.max(1));
    (PrintFeeder { producer }, PrintReader { consumer })
}
