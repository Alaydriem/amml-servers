use super::{DetailActivity, DetailImages, DetailNews};

/// One server details object after its limits are applied.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerDetails {
    pub host: Option<String>,
    pub port: u16,
    pub name: Option<String>,
    pub tagline: Option<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub images: DetailImages,
    pub news: Option<DetailNews>,
    pub activities: Vec<DetailActivity>,
}
