//! Values of controls being dragged. The engine hears a drag at once but
//! the project only on release, so editors read these first and their
//! pictures follow the knob instead of jumping when it lets go.

use gpui::{App, Global};
use studio_core::ProcessorKey;
use studio_plugin::ParamId;

/// The values under drag. Usually empty, one entry while a control moves.
#[derive(Debug, Default)]
pub(crate) struct LiveParams {
    values: Vec<(ProcessorKey, ParamId, f64)>,
}

impl Global for LiveParams {}

impl LiveParams {
    /// Every value of `key` under drag.
    pub(crate) fn of(cx: &App, key: ProcessorKey) -> Vec<(ParamId, f64)> {
        cx.try_global::<Self>().map_or_else(Vec::new, |live| {
            live.values
                .iter()
                .filter(|(owner, _, _)| *owner == key)
                .map(|(_, id, value)| (*id, *value))
                .collect()
        })
    }

    /// Records a drag of `param` to `value` and repaints the editors that
    /// observe it.
    pub(crate) fn set(key: ProcessorKey, param: ParamId, value: f64, cx: &mut App) {
        let live = cx.default_global::<Self>();
        match live
            .values
            .iter_mut()
            .find(|(owner, id, _)| *owner == key && *id == param)
        {
            Some(entry) => entry.2 = value,
            None => live.values.push((key, param, value)),
        }
    }

    /// Forgets every dragged value of `key`: the project changed, so it
    /// holds the values to show.
    pub(crate) fn clear_owner(key: ProcessorKey, cx: &mut App) {
        let stale = cx
            .try_global::<Self>()
            .is_some_and(|live| live.values.iter().any(|(owner, _, _)| *owner == key));
        if stale {
            cx.global_mut::<Self>()
                .values
                .retain(|(owner, _, _)| *owner != key);
        }
    }

    /// Ends the drag of `param` of `key`: the project holds its value now.
    pub(crate) fn clear(key: ProcessorKey, param: ParamId, cx: &mut App) {
        if cx.try_global::<Self>().is_none() {
            return;
        }
        cx.global_mut::<Self>()
            .values
            .retain(|(owner, id, _)| !(*owner == key && *id == param));
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;
    use studio_core::{ChannelId, EffectSlotId, ProcessorKey};
    use studio_plugin::ParamId;

    use super::LiveParams;

    const SYNTH: ProcessorKey = ProcessorKey::Channel(ChannelId(1));
    const DELAY: ProcessorKey = ProcessorKey::Effect(EffectSlotId(2));

    #[gpui::test]
    fn a_drag_is_read_until_it_ends(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert!(LiveParams::of(cx, SYNTH).is_empty());
            LiveParams::set(SYNTH, ParamId(3), 0.25, cx);
            LiveParams::set(SYNTH, ParamId(3), 0.5, cx);
            LiveParams::set(DELAY, ParamId(3), 0.75, cx);
            assert_eq!(LiveParams::of(cx, SYNTH), vec![(ParamId(3), 0.5)]);
            LiveParams::clear(SYNTH, ParamId(3), cx);
            assert!(LiveParams::of(cx, SYNTH).is_empty());
            assert_eq!(LiveParams::of(cx, DELAY), vec![(ParamId(3), 0.75)]);
        });
    }

    #[gpui::test]
    fn a_project_change_forgets_a_processors_drags(cx: &mut TestAppContext) {
        cx.update(|cx| {
            LiveParams::set(SYNTH, ParamId(1), 0.1, cx);
            LiveParams::set(SYNTH, ParamId(2), 0.2, cx);
            LiveParams::set(DELAY, ParamId(1), 0.3, cx);
            LiveParams::clear_owner(SYNTH, cx);
            assert!(LiveParams::of(cx, SYNTH).is_empty());
            assert_eq!(LiveParams::of(cx, DELAY).len(), 1);
        });
    }

    #[gpui::test]
    fn editors_hear_every_drag_step(cx: &mut TestAppContext) {
        let heard = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = heard.clone();
        let _watch =
            cx.update(|cx| cx.observe_global::<LiveParams>(move |_| count.set(count.get() + 1)));
        for step in 0..3 {
            cx.update(|cx| LiveParams::set(SYNTH, ParamId(1), f64::from(step), cx));
        }
        assert_eq!(heard.get(), 3);
    }
}
