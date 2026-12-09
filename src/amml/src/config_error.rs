/// Why the settings file gave no settings.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("the loader gave no config folder")]
    NoFolder,
    #[error("cannot read the settings file: {0}")]
    Read(std::io::Error),
    #[error("cannot parse the settings file: {0}")]
    Parse(hcl::Error),
}
