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
