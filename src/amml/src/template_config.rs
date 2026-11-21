use serde::Deserialize;

/// The mod's saved settings, read from `config.hcl` through the manager. A missing key keeps its default.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct TemplateConfig {}
