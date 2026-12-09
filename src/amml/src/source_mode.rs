use serde::Deserialize;

/// Where the Servers tab gets its servers from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceMode {
    /// The records of the panel, served by the local listener.
    #[default]
    List,
    /// A list server at a URL.
    Url,
}
