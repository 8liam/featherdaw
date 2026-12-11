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

/// FL Studio's playlist "Edit patterns in" setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PatternEditTarget {
    /// Follow [`pattern_editor`]'s automatic rule.
    #[default]
    Automatic,
    /// Always the channel rack.
    ChannelRack,
    /// Always the piano roll.
    PianoRoll,
}

/// Where `pattern` opens under the "Edit patterns in" setting. A forced
/// piano roll keeps the channel the automatic rule would pick, else
/// `selected`. `alternate` (Alt) picks the other editor.
pub fn pattern_editor_in(
    pattern: &Pattern,
    selected: Option<ChannelId>,
    alternate: bool,
    target: PatternEditTarget,
) -> Option<PatternEditor> {
    let piano_roll = match target {
        PatternEditTarget::Automatic => return pattern_editor(pattern, selected, alternate),
        PatternEditTarget::ChannelRack => alternate,
        PatternEditTarget::PianoRoll => !alternate,
    };
    if !piano_roll {
        return Some(PatternEditor::ChannelRack);
    }
    match pattern_editor(pattern, selected, false) {
        Some(PatternEditor::PianoRoll(channel)) => Some(PatternEditor::PianoRoll(channel)),
        _ => selected.map(PatternEditor::PianoRoll),
    }
}
