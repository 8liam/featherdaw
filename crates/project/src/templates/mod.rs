//! Project templates: built-ins made in code and user templates on disk.

mod builtin;
mod config;
mod types;
mod user;

pub use types::BuiltinTemplate;
pub use user::{
    check_template_name, list_user_templates, load_user_template, save_user_template,
    user_templates_dir,
};

#[cfg(test)]
mod tests;
