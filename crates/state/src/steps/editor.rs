//! FL Studio's "Edit patterns in > Automatic" rule.

use studio_core::{ChannelId, Pattern};

use super::lane::melodic_lane;

/// Where a pattern opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternEditor {
    /// The piano roll, on this channel.
    PianoRoll(ChannelId),
    /// The channel rack.
    ChannelRack,
}

/// The piano roll when the pattern holds piano roll notes, else the channel
/// rack. `alternate` (Alt) picks the other one. The piano roll keeps
/// `selected` when it has notes in the pattern, else takes the first channel
/// that does; with none, it keeps `selected`. `None` when the piano roll is
/// wanted but there is no channel at all.
pub fn pattern_editor(
    pattern: &Pattern,
    selected: Option<ChannelId>,
    alternate: bool,
) -> Option<PatternEditor> {
    let mut melodic = pattern.lanes.iter().filter(|lane| melodic_lane(lane));
    let first = melodic.next().map(|lane| lane.channel);
    let keeps_selected = selected.is_some_and(|channel| {
        pattern
            .lanes
            .iter()
            .any(|lane| lane.channel == channel && melodic_lane(lane))
    });
    let target = if keeps_selected { selected } else { first };
    let piano_roll = target.is_some() != alternate;
    if piano_roll {
        target.or(selected).map(PatternEditor::PianoRoll)
    } else {
        Some(PatternEditor::ChannelRack)
    }
}
