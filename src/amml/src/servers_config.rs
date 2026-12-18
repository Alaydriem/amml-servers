use std::path::Path;

use serde::Deserialize;
use servers_core::{Catalog, ServerRecord};

use crate::{ConfigError, ServerItem, SourceConfig};

/// The mod's saved settings, read from `config.hcl` through the manager. A missing key keeps its default.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct ServersConfig {
    pub source: SourceConfig,
    #[serde(deserialize_with = "ServerItem::list")]
    pub servers: Vec<ServerRecord>,
    /// Whether the start screen's "Join the action" row shows these servers (the `MainMenu` layout goes to the mod).
    pub main_menu: bool,
}

impl Default for ServersConfig {
    fn default() -> Self {
        Self { source: SourceConfig::default(), servers: Vec::new(), main_menu: true }
    }
}

impl ServersConfig {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        hcl::from_str(text).map_err(ConfigError::Parse)
    }

    /// Reads `<config_dir>/config.hcl`.
    pub fn read(config_dir: Option<&Path>) -> Result<Self, ConfigError> {
        let dir = config_dir.ok_or(ConfigError::NoFolder)?;
        let text = std::fs::read_to_string(dir.join("config.hcl")).map_err(ConfigError::Read)?;
        Self::parse(&text)
    }

    /// The catalog for a listener at `base`; the first server is the banner.
    pub fn catalog(&self, base: String) -> Catalog {
        Catalog::new(self.servers.clone(), base)
    }
}
