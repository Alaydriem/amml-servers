use serde::{Deserialize, Deserializer};
use servers_core::ServerRecord;

/// One entry of the `servers` list as the panel saves it. An image or details URL that is an empty string means none.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ServerItem {
    name: String,
    host: String,
    port: u16,
    motd: String,
    description: String,
    background: String,
    logo: String,
    card: String,
    details: String,
}

impl ServerItem {
    /// Reads the whole `servers` list into records.
    pub fn list<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<ServerRecord>, D::Error> {
        let items = Vec::<ServerItem>::deserialize(deserializer)?;
        Ok(items.into_iter().map(ServerRecord::from).collect())
    }

    fn image(file: String) -> Option<String> {
        if file.is_empty() { None } else { Some(file) }
    }
}

impl From<ServerItem> for ServerRecord {
    fn from(item: ServerItem) -> Self {
        Self {
            name: item.name,
            host: item.host,
            port: item.port,
            motd: item.motd,
            description: item.description,
            background: ServerItem::image(item.background),
            logo: ServerItem::image(item.logo),
            card: ServerItem::image(item.card),
            details_url: ServerItem::image(item.details),
        }
    }
}
