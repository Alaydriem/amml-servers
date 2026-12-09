/// Why a details file could not be read at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DetailsError {
    #[error("the details file is over 256 KB")]
    TooLarge,
    #[error("the details file is not JSON")]
    NotJson,
    #[error("the details file is neither an object nor an array")]
    NotDetails,
}
