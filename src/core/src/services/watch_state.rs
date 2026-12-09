/// What the status watcher thread reads under its lock.
#[derive(Debug, Default)]
pub(crate) struct WatchState {
    pub targets: Vec<(String, u16)>,
    pub wake: bool,
    pub stop: bool,
}
