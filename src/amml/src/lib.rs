//! The mod. `enable` listens to the loader and starts the link to the mod manager; `disable` drops both.

#![deny(unsafe_code)]

mod template_config;
mod template_mod;

pub use template_config::TemplateConfig;
pub use template_mod::TemplateMod;

amml_api::amml_mod!(TemplateMod);
