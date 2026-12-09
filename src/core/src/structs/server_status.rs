/// What a server answers on `GET /v1/join`: its name, game version and player counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerStatus {
    pub name: String,
    pub version: String,
    pub players: u32,
    pub max_players: u32,
}
