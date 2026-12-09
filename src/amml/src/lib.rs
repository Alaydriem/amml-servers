//! The mod. `enable` listens to the loader and starts the link to the mod manager; `disable` drops both.

#![deny(unsafe_code)]

mod config_error;
mod server_item;
mod servers_config;
mod servers_mod;
mod servers_runtime;
mod source_config;
mod source_mode;

pub use config_error::ConfigError;
pub use server_item::ServerItem;
pub use servers_config::ServersConfig;
pub use servers_mod::ServersMod;
pub use servers_runtime::ServersRuntime;
pub use source_config::SourceConfig;
pub use source_mode::SourceMode;

amml_api::amml_mod!(ServersMod);
