/// Why an address could not be fetched.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FetchError {
    #[error("the address is not an http or https address")]
    BadUrl,
    #[error("the server could not be reached: {0}")]
    Network(String),
    #[error("the server answered with status {0}")]
    Status(u16),
    #[error("the answer is larger than the limit")]
    TooLarge,
    #[error("the answer is not a PNG or JPEG image")]
    NotImage,
}
