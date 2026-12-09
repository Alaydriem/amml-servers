/// One server shown in the Servers tab. Image fields hold file names only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerRecord {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub motd: String,
    pub description: String,
    pub background: Option<String>,
    pub logo: Option<String>,
    pub card: Option<String>,
    pub details_url: Option<String>,
}
