//! Mixer routing rules: where each track's output goes and which graphs are allowed.

use crate::config::{MAX_MIXER_SENDS, MIXER_SEND_LEVEL_MAX};
use crate::error::EditError;
use crate::ids::MixerTrackIndex;

use super::types::{Mixer, MixerTrack, Project};

impl MixerTrack {
    /// Every track this one feeds: its route, then its sends. Master feeds nothing.
    pub fn destinations(&self, own: MixerTrackIndex) -> impl Iterator<Item = MixerTrackIndex> + '_ {
        let feeds = own != MixerTrackIndex::MASTER;
        std::iter::once(self.route_to)
            .chain(self.sends.iter().map(|send| send.to))
            .filter(move |_| feeds)
    }

    /// The send into `to`, if there is one.
    pub fn send(&self, to: MixerTrackIndex) -> Option<&super::types::MixerSend> {
        self.sends.iter().find(|send| send.to == to)
    }
}

impl Mixer {
    /// Checks every track's route and sends: destinations exist, sends are
    /// unique, in range and not on master, and no output feeds back into itself.
    pub fn check_routing(&self) -> Result<(), EditError> {
        let count = self.tracks.len();
        for (index, track) in self.tracks.iter().enumerate() {
            let own = MixerTrackIndex(index as u16);
            if own != MixerTrackIndex::MASTER && usize::from(track.route_to.0) >= count {
                return Err(EditError::MixerTrackOutOfRange(track.route_to));
            }
            if own == MixerTrackIndex::MASTER && !track.sends.is_empty() {
                return Err(EditError::InvalidSend(own));
            }
            if track.sends.len() > MAX_MIXER_SENDS {
                return Err(EditError::LimitReached);
            }
            for (position, send) in track.sends.iter().enumerate() {
                if usize::from(send.to.0) >= count {
                    return Err(EditError::MixerTrackOutOfRange(send.to));
                }
                let duplicate = track.sends[..position]
                    .iter()
                    .any(|other| other.to == send.to);
                let level_ok = (0.0..=MIXER_SEND_LEVEL_MAX).contains(&send.level);
                if send.to == own || duplicate || !level_ok {
                    return Err(EditError::InvalidSend(own));
                }
            }
        }
        match self.find_cycle() {
            Some(track) => Err(EditError::MixerCycle(track)),
            None => Ok(()),
        }
    }

    /// A track that is part of a routing loop, if any. Destinations out of
    /// range are ignored.
    pub fn find_cycle(&self) -> Option<MixerTrackIndex> {
        #[derive(Clone, Copy, PartialEq)]
        enum Mark {
            New,
            Open,
            Done,
        }
        let count = self.tracks.len();
        let mut marks = vec![Mark::New; count];
        // Iterative depth-first search: (track, next destination to visit).
        let mut stack: Vec<(usize, usize)> = Vec::with_capacity(count);
        for start in 0..count {
            if marks[start] != Mark::New {
                continue;
            }
            marks[start] = Mark::Open;
            stack.push((start, 0));
            while let Some(&mut (track, ref mut next)) = stack.last_mut() {
                let own = MixerTrackIndex(track as u16);
                let destination = self.tracks[track].destinations(own).nth(*next);
                *next += 1;
                match destination.map(|to| usize::from(to.0)) {
                    Some(to) if to >= count => {}
                    Some(to) => match marks[to] {
                        Mark::Open => return Some(MixerTrackIndex(to as u16)),
                        Mark::New => {
                            marks[to] = Mark::Open;
                            stack.push((to, 0));
                        }
                        Mark::Done => {}
                    },
                    None => {
                        marks[track] = Mark::Done;
                        stack.pop();
                    }
                }
            }
        }
        None
    }
}

impl Project {
    /// Whether `from` may send to `to` without breaking a routing rule. The
    /// send's level is not checked.
    pub fn can_send(&self, from: MixerTrackIndex, to: MixerTrackIndex) -> bool {
        let mut mixer = self.mixer.clone();
        let Some(track) = mixer.tracks.get_mut(usize::from(from.0)) else {
            return false;
        };
        if track.send(to).is_some() {
            return false;
        }
        track.sends.push(super::types::MixerSend { to, level: 0.0 });
        mixer.check_routing().is_ok()
    }

    /// Whether `from` may route its output to `to` without creating a loop.
    pub fn can_route(&self, from: MixerTrackIndex, to: MixerTrackIndex) -> bool {
        let mut mixer = self.mixer.clone();
        let Some(track) = mixer.tracks.get_mut(usize::from(from.0)) else {
            return false;
        };
        track.route_to = to;
        mixer.check_routing().is_ok()
    }
}

impl Mixer {
    /// Edits that unmute every track and end every solo, one per changed
    /// setting. Empty when nothing is muted or soloed.
    pub fn unmute_all_edits(&self) -> Vec<crate::edit::Edit> {
        use crate::edit::{Edit, MixerTrackField};
        self.tracks
            .iter()
            .enumerate()
            .flat_map(|(index, track)| {
                let index = MixerTrackIndex(index as u16);
                let muted = track.muted.then_some(MixerTrackField::Muted(false));
                let solo = track.solo.then_some(MixerTrackField::Solo(false));
                muted
                    .into_iter()
                    .chain(solo)
                    .map(move |field| Edit::SetMixerTrack { index, field })
            })
            .collect()
    }
}
