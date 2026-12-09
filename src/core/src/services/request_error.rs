/// Why a request could not be read.
#[derive(Debug)]
pub enum RequestError {
    /// The bytes are not an HTTP request: answer 400.
    Malformed,
    /// The request is over the size limit, or the read failed or timed out: drop it.
    Dropped,
}
