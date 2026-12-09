//! Splits a block at its event offsets, so events apply on their exact frame.

use crate::config::CHANNELS;
use crate::processor::{EventKind, ProcessBlock};

/// A processor that renders frame ranges and handles events between them.
pub(super) trait Segmented {
    /// Applies one event.
    fn event(&mut self, kind: &EventKind);
    /// Renders equally long input and output slices.
    fn render(&mut self, inputs: [&[f32]; CHANNELS], outputs: [&mut [f32]; CHANNELS]);
}

/// Renders `block`, applying each event at its offset.
pub(super) fn run(processor: &mut impl Segmented, block: &mut ProcessBlock<'_>) {
    let frames = block.frames;
    let mut start = 0;
    for event in block.events {
        let at = (event.offset as usize).clamp(start, frames);
        if at > start {
            segment(processor, block, start, at);
        }
        processor.event(&event.kind);
        start = at;
    }
    if frames > start {
        segment(processor, block, start, frames);
    }
}

fn segment(processor: &mut impl Segmented, block: &mut ProcessBlock<'_>, from: usize, to: usize) {
    let [in_left, in_right] = block.inputs;
    let [out_left, out_right] = &mut block.outputs;
    processor.render(
        [&in_left[from..to], &in_right[from..to]],
        [&mut out_left[from..to], &mut out_right[from..to]],
    );
}
