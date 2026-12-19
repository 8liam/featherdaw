//! The one-time GitHub star request in the settings file. Self-contained, so
//! `tests/star_prompt.rs` can run it in its own process.

use studio_project::{ProjectError, load_settings, save_settings};

/// Records that the star request was shown. Gives `false` when it already was.
pub(crate) fn claim_star_prompt() -> Result<bool, ProjectError> {
    let mut settings = load_settings()?;
    if settings.star_prompt_shown {
        return Ok(false);
    }
    settings.star_prompt_shown = true;
    save_settings(&settings)?;
    Ok(true)
}
