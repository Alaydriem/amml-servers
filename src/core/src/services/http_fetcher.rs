use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

use crate::errors::FetchError;
use crate::structs::FetchedImage;

const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];

/// Fetches a details file or an image over http or https.
#[derive(Clone)]
pub struct HttpFetcher {
    agent: Agent,
    image_agent: Agent,
}

impl HttpFetcher {
    /// Largest details file, in bytes.
    pub const MAX_DETAILS: u64 = 256 * 1024;
    /// Largest image, in bytes.
    pub const MAX_IMAGE: u64 = 10 * 1024 * 1024;
    /// Most redirects one fetch follows.
    pub const MAX_REDIRECTS: u32 = 3;

    /// `timeout` bounds the whole fetch of a details file, `image_timeout` that of an image; both cover redirects
    /// and body.
    pub fn new(timeout: Duration, image_timeout: Duration) -> Self {
        Self { agent: Self::agent(timeout), image_agent: Self::agent(image_timeout) }
    }

    fn agent(timeout: Duration) -> Agent {
        // ring builds with no extra tools; the files are public, so post-quantum key exchange adds nothing
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .max_redirects(Self::MAX_REDIRECTS)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .build();
        Agent::new_with_config(config)
    }

    /// The body of a 200 answer, at most `max_bytes` long.
    pub fn fetch(&self, url: &str, max_bytes: u64) -> Result<Vec<u8>, FetchError> {
        self.get(&self.agent, url, max_bytes)
    }

    fn get(&self, agent: &Agent, url: &str, max_bytes: u64) -> Result<Vec<u8>, FetchError> {
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return Err(FetchError::BadUrl);
        }
        let mut response = agent.get(url).call().map_err(Self::map_error)?;
        let status = response.status().as_u16();
        if status != 200 {
            return Err(FetchError::Status(status));
        }
        // One byte more than the cap, so a body of exactly `max_bytes` passes and one more byte fails.
        response
            .body_mut()
            .with_config()
            .limit(max_bytes.saturating_add(1))
            .read_to_vec()
            .map_err(Self::map_error)
            .and_then(|bytes| if bytes.len() as u64 > max_bytes { Err(FetchError::TooLarge) } else { Ok(bytes) })
    }

    /// A PNG or JPEG image of at most `MAX_IMAGE` bytes, judged by its first bytes.
    pub fn fetch_image(&self, url: &str) -> Result<FetchedImage, FetchError> {
        let bytes = self.get(&self.image_agent, url, Self::MAX_IMAGE)?;
        let extension = if bytes.starts_with(PNG_SIGNATURE) {
            "png"
        } else if bytes.starts_with(JPEG_SIGNATURE) {
            "jpg"
        } else {
            return Err(FetchError::NotImage);
        };
        Ok(FetchedImage { bytes, extension })
    }

    fn map_error(error: ureq::Error) -> FetchError {
        match error {
            ureq::Error::BodyExceedsLimit(_) => FetchError::TooLarge,
            other => FetchError::Network(other.to_string()),
        }
    }
}
