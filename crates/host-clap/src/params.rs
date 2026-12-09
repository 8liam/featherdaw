//! CLAP parameter info to parameter descriptors.

use std::borrow::Cow;

use clack_extensions::params::{ParamInfoBuffer, ParamInfoFlags, PluginParams};
use clack_host::prelude::*;
use studio_plugin::{ParamCurve, ParamDescriptor, ParamId, ParamKind, ParamUnit};

use crate::config::{MAX_CHOICES, VALUE_TEXT_LEN};

/// Every visible parameter of the plugin, in the plugin's order.
pub(crate) fn descriptors(
    params: &PluginParams,
    plugin: &PluginMainThreadHandle,
) -> Vec<ParamDescriptor> {
    let mut buffer = ParamInfoBuffer::new();
    let mut out = Vec::new();
    for index in 0..params.count(plugin) {
        let Some(info) = params.get_info(plugin, index, &mut buffer) else {
            continue;
        };
        if info.flags.contains(ParamInfoFlags::IS_HIDDEN) {
            continue;
        }
        let id = info.id;
        let name = String::from_utf8_lossy(trim_nul(info.name)).into_owned();
        let (min, max, default) = (info.min_value, info.max_value, info.default_value);
        let stepped = info.flags.contains(ParamInfoFlags::IS_STEPPED);
        let kind = if !stepped {
            ParamKind::Continuous {
                unit: ParamUnit::None,
                curve: ParamCurve::Linear,
            }
        } else if min == 0.0 && max == 1.0 {
            ParamKind::Toggle
        } else if info.flags.contains(ParamInfoFlags::IS_ENUM) && max - min < MAX_CHOICES {
            let labels = (min.round() as i64..=max.round() as i64)
                .map(|step| Cow::Owned(value_text(params, plugin, id, step as f64)))
                .collect();
            ParamKind::Choice { labels }
        } else {
            ParamKind::Stepped {
                unit: ParamUnit::None,
            }
        };
        out.push(ParamDescriptor {
            id: ParamId(id.get()),
            name: Cow::Owned(name),
            min,
            max: if max > min { max } else { min + 1.0 },
            default: default.clamp(min, max.max(min)),
            kind,
        });
    }
    out
}

/// The plugin's text for a value, or the number when it has none.
pub(crate) fn value_text(
    params: &PluginParams,
    plugin: &PluginMainThreadHandle,
    id: ClapId,
    value: f64,
) -> String {
    let mut buffer = [0_u8; VALUE_TEXT_LEN];
    params
        .value_to_text(plugin, id, value, &mut buffer)
        .ok()
        .map(|text| String::from_utf8_lossy(trim_nul(text)).trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| format!("{value:.2}"))
}

fn trim_nul(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    &bytes[..end]
}
