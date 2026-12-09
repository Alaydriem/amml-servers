use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use super::details_cache::DetailsCache;
use super::details_watch_state::DetailsWatchState;
use crate::errors::DetailsError;
use crate::{DetailsBook, DetailsFile, HttpFetcher, ServerError};

type Shared = Arc<(Mutex<DetailsWatchState>, Condvar)>;

/// A details file fetched and parsed, with the bytes it came from.
struct Fetched {
    bytes: Vec<u8>,
    file: DetailsFile,
}

/// Keeps the details book of the listed URLs fresh on a background thread. A new list is first filled from the
/// cache, then fetched at once, then fetched again every `interval`. A failed fetch keeps the last good copy.
pub struct DetailsWatcher {
    shared: Shared,
}

impl DetailsWatcher {
    /// Most images downloaded at the same time.
    const MAX_IMAGE_THREADS: usize = 4;

    pub fn start(
        book: DetailsBook,
        fetcher: HttpFetcher,
        cache: DetailsCache,
        interval: Duration,
    ) -> Result<Self, ServerError> {
        let shared: Shared = Arc::new((Mutex::new(DetailsWatchState::default()), Condvar::new()));
        let thread_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("servers-details".into())
            .spawn(move || Self::run(&thread_shared, &book, &fetcher, &cache, interval))
            .map_err(ServerError::Thread)?;
        Ok(Self { shared })
    }

    /// Replaces the details URLs to fetch and fetches them now.
    pub fn watch(&self, urls: Vec<String>) {
        let (lock, wake) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        state.urls = urls;
        state.wake = true;
        wake.notify_all();
    }

    fn run(shared: &Shared, book: &DetailsBook, fetcher: &HttpFetcher, cache: &DetailsCache, interval: Duration) {
        let (lock, wake) = &**shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            state = wake
                .wait_timeout_while(state, interval, |state| !state.wake && !state.stop)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            if state.stop {
                return;
            }
            state.wake = false;
            let urls = state.urls.clone();
            drop(state);
            Self::load_cached(book, cache, &urls);
            Self::round(book, fetcher, cache, &urls);
            state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        }
    }

    // Fills the book from disk for URLs it holds nothing for, so details show before any answer arrives.
    fn load_cached(book: &DetailsBook, cache: &DetailsCache, urls: &[String]) {
        for url in urls.iter().filter(|url| book.get(url).is_none()) {
            let Some(bytes) = cache.load_file(url) else { continue };
            let Ok(file) = Self::parse(&bytes) else { continue };
            let images = Self::image_urls(&file)
                .into_iter()
                .map(|image| {
                    let name = cache.cached_image(&image);
                    (image, name)
                })
                .collect();
            book.record(url, Arc::new(Self::resolve(file, &images)));
        }
    }

    fn round(book: &DetailsBook, fetcher: &HttpFetcher, cache: &DetailsCache, urls: &[String]) {
        let fetched: Vec<(&String, Result<Fetched, String>)> = std::thread::scope(|scope| {
            let handles: Vec<_> =
                urls.iter().map(|url| (url, scope.spawn(move || Self::fetch(fetcher, url)))).collect();
            handles
                .into_iter()
                .map(|(url, handle)| (url, handle.join().unwrap_or_else(|_| Err("the fetch stopped".to_string()))))
                .collect()
        });

        // An image is downloaded again only when the file that names it changed or no copy of it is kept.
        let mut wanted: HashSet<String> = HashSet::new();
        let mut download: Vec<String> = Vec::new();
        for (url, result) in &fetched {
            let Ok(fetched) = result else { continue };
            let changed = cache.load_file(url).as_deref() != Some(fetched.bytes.as_slice());
            for image in Self::image_urls(&fetched.file) {
                wanted.insert(image.clone());
                if (changed || cache.cached_image(&image).is_none()) && !download.contains(&image) {
                    download.push(image);
                }
            }
        }
        let mut images: HashMap<String, Option<String>> = Self::download(fetcher, cache, download);
        for image in wanted {
            images.entry(image.clone()).or_insert_with(|| cache.cached_image(&image));
        }

        for (url, result) in fetched {
            match result {
                Ok(fetched) => {
                    cache.store_file(url, &fetched.bytes);
                    book.record(url, Arc::new(Self::resolve(fetched.file, &images)));
                }
                Err(reason) => book.fail(url, reason),
            }
        }
    }

    fn fetch(fetcher: &HttpFetcher, url: &str) -> Result<Fetched, String> {
        let bytes = fetcher.fetch(url, HttpFetcher::MAX_DETAILS).map_err(|error| error.to_string())?;
        let file = Self::parse(&bytes)?;
        Ok(Fetched { bytes, file })
    }

    // A file whose every item was refused is an error, so it never replaces a good copy.
    fn parse(bytes: &[u8]) -> Result<DetailsFile, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| DetailsError::NotJson.to_string())?;
        let file = DetailsFile::parse(text).map_err(|error| error.to_string())?;
        if file.servers.is_empty() && file.refused > 0 {
            return Err("every item of the details file was refused".to_string());
        }
        Ok(file)
    }

    // Downloads the images, at most `MAX_IMAGE_THREADS` at a time. Each gives its file name: a fresh download, else
    // the copy kept earlier, else nothing.
    fn download(fetcher: &HttpFetcher, cache: &DetailsCache, urls: Vec<String>) -> HashMap<String, Option<String>> {
        let queue = Mutex::new(urls);
        let done = Mutex::new(HashMap::new());
        std::thread::scope(|scope| {
            let workers = Self::MAX_IMAGE_THREADS.min(queue.lock().unwrap_or_else(PoisonError::into_inner).len());
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let next = queue.lock().unwrap_or_else(PoisonError::into_inner).pop();
                        let Some(url) = next else { return };
                        let name = fetcher
                            .fetch_image(&url)
                            .ok()
                            .and_then(|image| cache.store_image(&url, &image))
                            .or_else(|| cache.cached_image(&url));
                        done.lock().unwrap_or_else(PoisonError::into_inner).insert(url, name);
                    }
                });
            }
        });
        done.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    fn image_urls(file: &DetailsFile) -> Vec<String> {
        file.servers
            .iter()
            .flat_map(|server| {
                let images = &server.images;
                [&images.banner, &images.background, &images.logo, &images.creator, &images.card]
                    .into_iter()
                    .chain(server.activities.iter().map(|activity| &activity.image))
                    .flatten()
                    .cloned()
            })
            .collect()
    }

    // Swaps every image URL for its file name; an image with none becomes `None`.
    fn resolve(mut file: DetailsFile, images: &HashMap<String, Option<String>>) -> DetailsFile {
        let swap = |slot: &mut Option<String>| {
            *slot = slot.take().and_then(|url| images.get(&url).cloned().flatten());
        };
        for server in &mut file.servers {
            let slots = &mut server.images;
            for slot in [&mut slots.banner, &mut slots.background, &mut slots.logo, &mut slots.creator, &mut slots.card]
            {
                swap(slot);
            }
            for activity in &mut server.activities {
                swap(&mut activity.image);
            }
        }
        file
    }
}

impl Drop for DetailsWatcher {
    // The thread ends after the round it is in; it is not joined, so a slow server never holds the caller.
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).stop = true;
        wake.notify_all();
    }
}
