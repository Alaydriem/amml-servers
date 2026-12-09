use serde::Deserialize;
use serde_json::Value;

use super::{DetailActivity, DetailImages, DetailNews, ServerDetails};
use crate::errors::DetailsError;

const MAX_BYTES: usize = 256 * 1024;
const MAX_ACTIVITIES: usize = 10;
const NAME_CHARS: usize = 64;
const DESCRIPTION_CHARS: usize = 1000;
const FORMAT: u64 = 1;
const DEFAULT_PORT: u16 = 19132;

/// The servers of one details file, and how many items were refused.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailsFile {
    pub servers: Vec<ServerDetails>,
    pub refused: usize,
}

#[derive(Deserialize)]
struct RawDetails {
    format: Option<u64>,
    host: Option<String>,
    port: Option<u16>,
    name: Option<String>,
    tagline: Option<String>,
    description: Option<String>,
    creator: Option<String>,
    #[serde(default)]
    images: RawImages,
    news: Option<RawNews>,
    #[serde(default)]
    activities: Vec<RawActivity>,
}

#[derive(Deserialize, Default)]
struct RawImages {
    banner: Option<String>,
    background: Option<String>,
    logo: Option<String>,
    creator: Option<String>,
    card: Option<String>,
}

#[derive(Deserialize)]
struct RawNews {
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct RawActivity {
    #[serde(default)]
    title: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    description: String,
    image: Option<String>,
}

impl DetailsFile {
    /// Reads one details object or an array of them. An item that is not a
    /// format-1 object is counted in `refused` and left out.
    pub fn parse(text: &str) -> Result<DetailsFile, DetailsError> {
        if text.len() > MAX_BYTES {
            return Err(DetailsError::TooLarge);
        }
        let value: Value = serde_json::from_str(text).map_err(|_| DetailsError::NotJson)?;
        let items = match value {
            Value::Array(items) => items,
            Value::Object(_) => vec![value],
            _ => return Err(DetailsError::NotDetails),
        };
        let mut file = DetailsFile::default();
        for item in items {
            match serde_json::from_value::<RawDetails>(item) {
                Ok(raw) if raw.format == Some(FORMAT) => file.servers.push(Self::server(raw)),
                _ => file.refused += 1,
            }
        }
        Ok(file)
    }

    fn server(raw: RawDetails) -> ServerDetails {
        ServerDetails {
            host: Self::text(raw.host, usize::MAX),
            port: raw.port.unwrap_or(DEFAULT_PORT),
            name: Self::text(raw.name, NAME_CHARS),
            tagline: Self::text(raw.tagline, NAME_CHARS),
            description: Self::text(raw.description, DESCRIPTION_CHARS),
            creator: Self::text(raw.creator, NAME_CHARS),
            images: DetailImages {
                banner: Self::text(raw.images.banner, usize::MAX),
                background: Self::text(raw.images.background, usize::MAX),
                logo: Self::text(raw.images.logo, usize::MAX),
                creator: Self::text(raw.images.creator, usize::MAX),
                card: Self::text(raw.images.card, usize::MAX),
            },
            news: raw.news.map(|news| DetailNews {
                title: Self::cut(news.title, NAME_CHARS),
                description: Self::cut(news.description, DESCRIPTION_CHARS),
            }),
            activities: raw
                .activities
                .into_iter()
                .take(MAX_ACTIVITIES)
                .map(|activity| DetailActivity {
                    title: Self::cut(activity.title, NAME_CHARS),
                    subtitle: Self::cut(activity.subtitle, NAME_CHARS),
                    description: Self::cut(activity.description, DESCRIPTION_CHARS),
                    image: Self::text(activity.image, usize::MAX),
                })
                .collect(),
        }
    }

    /// A blank string counts as absent; anything else is cut to `limit` characters.
    fn text(value: Option<String>, limit: usize) -> Option<String> {
        value.filter(|text| !text.trim().is_empty()).map(|text| Self::cut(text, limit))
    }

    fn cut(text: String, limit: usize) -> String {
        match text.char_indices().nth(limit) {
            Some((index, _)) => text[..index].to_owned(),
            None => text,
        }
    }
}
