use serde::Deserialize;

use crate::SourceMode;

/// The `source` section of the settings.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SourceConfig {
    pub mode: SourceMode,
    pub url: String,
}
