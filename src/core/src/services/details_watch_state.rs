/// What the details watcher thread reads under its lock.
#[derive(Debug, Default)]
pub(crate) struct DetailsWatchState {
    pub urls: Vec<String>,
    pub wake: bool,
    pub stop: bool,
}
