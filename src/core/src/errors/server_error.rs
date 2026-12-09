/// Why the local server or the status watcher could not start.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("cannot bind the loopback listener: {0}")]
    Bind(std::io::Error),
    #[error("cannot start a thread: {0}")]
    Thread(std::io::Error),
}
