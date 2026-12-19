//! The GitHub star request is claimed once and stays claimed. Runs in its own
//! process, so no other test writes the settings file at the same time.

#![allow(clippy::unwrap_used, reason = "test")]

#[path = "../src/utils/star_prompt.rs"]
mod star_prompt;

use studio_project::load_settings;

#[test]
fn the_star_prompt_is_claimed_once() {
    studio_utils::paths::isolate_config_dir();
    assert!(!load_settings().unwrap().star_prompt_shown);
    assert!(star_prompt::claim_star_prompt().unwrap());
    assert!(load_settings().unwrap().star_prompt_shown);
    assert!(!star_prompt::claim_star_prompt().unwrap());
}
