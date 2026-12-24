//! Offline AI mixing: turns analysis and project state into control commands.
//!
//! Two features, both offline (no live DJ, no time-stretch, no network):
//!
//! - Song mix assistant: [`mix_analyze`] renders each mixer insert, measures
//!   it and suggests routing, pan, EQ, compression, fader levels and a master
//!   limiter. [`mix_apply_suggestions`] applies the plan.
//! - Set builder: [`set_plan`] analyzes finished tracks, orders them and
//!   plans crossfades; [`set_build`] applies the plan; [`set_render`] writes
//!   the WAV file and checks it.
//!
//! Plans are [`CommandPlan`]s: stages of `studio_control::Command`s with a
//! text report, so a client can explain or edit them before applying.
//! [`tool_specs`] lists one MCP tool per entry point.

mod camelot;
pub mod config;
mod error;
mod measure;
mod mix;
mod mixer;
mod params;
mod plan;
mod set;
mod types;

pub use camelot::Camelot;
pub use error::MixError;
pub use mix::{low_end_by_name, mix_analyze, mix_apply_suggestions};
pub use params::Params;
pub use plan::{Recorder, apply_plan, apply_plan_in_session};
pub use set::{
    OrderItem, bpm_diff_pct, fold_bpm, key_distance, order_indices, set_build, set_plan, set_render,
};
pub use types::*;

/// One MCP tool per entry point, with input schemas.
pub fn tool_specs() -> Vec<ToolSpec> {
    use config::tools::*;
    fn schema<T: schemars::JsonSchema>() -> serde_json::Value {
        serde_json::to_value(schemars::schema_for!(T)).unwrap_or_default()
    }
    vec![
        ToolSpec {
            name: MIX_ANALYZE,
            description: MIX_ANALYZE_DESCRIPTION,
            input_schema: schema::<MixAnalyzeRequest>(),
        },
        ToolSpec {
            name: MIX_APPLY,
            description: MIX_APPLY_DESCRIPTION,
            input_schema: schema::<MixApplyRequest>(),
        },
        ToolSpec {
            name: SET_PLAN,
            description: SET_PLAN_DESCRIPTION,
            input_schema: schema::<SetPlanRequest>(),
        },
        ToolSpec {
            name: SET_BUILD,
            description: SET_BUILD_DESCRIPTION,
            input_schema: schema::<SetBuildRequest>(),
        },
        ToolSpec {
            name: SET_RENDER,
            description: SET_RENDER_DESCRIPTION,
            input_schema: schema::<SetRenderRequest>(),
        },
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_tool_has_an_object_schema() {
        let specs = super::tool_specs();
        assert_eq!(specs.len(), 5);
        for spec in specs {
            assert_eq!(spec.input_schema["type"], "object", "{}", spec.name);
        }
    }
}
