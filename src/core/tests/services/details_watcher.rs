// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use servers_core::{DetailsBook, DetailsCache, DetailsWatcher, HttpFetcher};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

type Routes = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;
type Requests = Arc<Mutex<Vec<String>>>;

// A loopback http server. Each path answers from `routes` (404 when absent); every asked path is logged.
struct Fake {
    port: u16,
    routes: Routes,
    requests: Requests,
}

impl Fake {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let routes: Routes = Arc::default();
        let requests: Requests = Arc::default();
        let (thread_routes, thread_requests) = (Arc::clone(&routes), Arc::clone(&requests));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let (routes, requests) = (Arc::clone(&thread_routes), Arc::clone(&thread_requests));
                std::thread::spawn(move || {
                    stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                    let mut buffer = vec![0u8; 4096];
                    let read = stream.read(&mut buffer).unwrap_or(0);
                    let text = String::from_utf8_lossy(&buffer[..read]).to_string();
                    let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
                    requests.lock().unwrap().push(path.clone());
                    let (status, body) = routes.lock().unwrap().get(&path).cloned().unwrap_or((404, Vec::new()));
                    let mut answer =
                        format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())
                            .into_bytes();
                    answer.extend_from_slice(&body);
                    let _ = stream.write_all(&answer);
                });
            }
        });
        Self { port, routes, requests }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn set(&self, path: &str, status: u16, body: &[u8]) {
        self.routes.lock().unwrap().insert(path.to_string(), (status, body.to_vec()));
    }

    fn count(&self, path: &str) -> usize {
        self.requests.lock().unwrap().iter().filter(|asked| *asked == path).count()
    }
}

fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn start(cache_dir: &std::path::Path, interval: Duration) -> (DetailsBook, DetailsCache, DetailsWatcher) {
    let book = DetailsBook::new();
    let cache = DetailsCache::new(cache_dir.to_path_buf());
    let watcher = DetailsWatcher::start(
        book.clone(),
        HttpFetcher::new(Duration::from_secs(2), Duration::from_secs(2)),
        cache.clone(),
        interval,
    )
    .unwrap();
    (book, cache, watcher)
}

fn details(name: &str, logo: &str) -> Vec<u8> {
    format!(r#"{{"format":1,"host":"h.example","name":"{name}","images":{{"logo":"{logo}"}}}}"#).into_bytes()
}

#[test]
fn a_cached_copy_is_recorded_before_the_first_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let url = format!("http://127.0.0.1:{closed}/d.json");
    DetailsCache::new(dir.path().to_path_buf()).store_file(&url, br#"{"format":1,"name":"Cached"}"#);
    let (book, _cache, watcher) = start(dir.path(), Duration::from_secs(3600));
    watcher.watch(vec![url.clone()]);
    let until = Instant::now() + Duration::from_secs(1);
    while book.get(&url).is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let file = book.get(&url).unwrap();
    assert_eq!(file.servers[0].name.as_deref(), Some("Cached"));
    assert!(wait_until(|| book.problem(&url).is_some()));
    assert!(book.get(&url).is_some());
}

#[test]
fn a_fetch_records_the_file_and_its_images() {
    let fake = Fake::start();
    let logo = fake.url("/logo.png");
    fake.set("/d.json", 200, &details("Fetched", &logo));
    fake.set("/logo.png", 200, PNG);
    let dir = tempfile::tempdir().unwrap();
    let (book, cache, watcher) = start(dir.path(), Duration::from_secs(3600));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some()));
    let server = book.get(&url).unwrap().servers[0].clone();
    let name = server.images.logo.unwrap();
    assert_eq!(std::fs::read(cache.dir().join(&name)).unwrap(), PNG);
    assert_eq!(cache.cached_image(&logo), Some(name));
    assert!(book.problem(&url).is_none());
}

#[test]
fn a_bad_image_leaves_the_rest_of_the_details() {
    let fake = Fake::start();
    fake.set("/d.json", 200, &details("Named", &fake.url("/missing.png")));
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_secs(3600));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some()));
    let server = book.get(&url).unwrap().servers[0].clone();
    assert_eq!(server.images.logo, None);
    assert_eq!(server.name.as_deref(), Some("Named"));
    assert_eq!(server.host.as_deref(), Some("h.example"));
}

#[test]
fn a_failed_image_falls_back_to_its_cached_file() {
    let fake = Fake::start();
    let logo = fake.url("/logo.png");
    fake.set("/d.json", 200, &details("Named", &logo));
    fake.set("/logo.png", 200, PNG);
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_millis(200));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some_and(|file| file.servers[0].images.logo.is_some())));
    let first = book.get(&url).unwrap().servers[0].images.logo.clone();
    fake.set("/logo.png", 500, b"");
    fake.set("/d.json", 200, &details("Second", &logo));
    let asked = fake.count("/logo.png");
    assert!(wait_until(|| book.get(&url).is_some_and(|file| file.servers[0].name.as_deref() == Some("Second"))));
    assert!(fake.count("/logo.png") > asked);
    assert_eq!(book.get(&url).unwrap().servers[0].images.logo, first);
}

#[test]
fn an_unchanged_file_makes_no_image_requests() {
    let fake = Fake::start();
    let logo = fake.url("/logo.png");
    fake.set("/d.json", 200, &details("Same", &logo));
    fake.set("/logo.png", 200, PNG);
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_millis(100));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some_and(|file| file.servers[0].images.logo.is_some())));
    assert!(wait_until(|| fake.count("/d.json") >= 4));
    assert_eq!(fake.count("/logo.png"), 1);
}

#[test]
fn a_changed_file_downloads_its_images_again() {
    let fake = Fake::start();
    let logo = fake.url("/logo.png");
    fake.set("/d.json", 200, &details("One", &logo));
    fake.set("/logo.png", 200, PNG);
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_millis(100));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some_and(|file| file.servers[0].images.logo.is_some())));
    fake.set("/d.json", 200, &details("Two", &logo));
    assert!(wait_until(|| book.get(&url).is_some_and(|file| file.servers[0].name.as_deref() == Some("Two"))));
    assert_eq!(fake.count("/logo.png"), 2);
}

#[test]
fn a_failed_fetch_keeps_the_last_good_copy() {
    let fake = Fake::start();
    fake.set("/d.json", 200, &details("First", &fake.url("/none.png")));
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_millis(200));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some()));
    fake.set("/d.json", 500, b"");
    assert!(wait_until(|| book.problem(&url).is_some()));
    assert_eq!(book.get(&url).unwrap().servers[0].name.as_deref(), Some("First"));
}

#[test]
fn the_same_image_url_is_downloaded_once_per_round() {
    let fake = Fake::start();
    let logo = fake.url("/shared.png");
    let body = format!(
        r#"[{{"format":1,"host":"a.example","images":{{"logo":"{logo}"}}}},{{"format":1,"host":"b.example","images":{{"logo":"{logo}","card":"{logo}"}}}}]"#
    );
    fake.set("/d.json", 200, body.as_bytes());
    fake.set("/e.json", 200, body.as_bytes());
    fake.set("/shared.png", 200, PNG);
    let dir = tempfile::tempdir().unwrap();
    let (book, _cache, watcher) = start(dir.path(), Duration::from_secs(3600));
    let (first, second) = (fake.url("/d.json"), fake.url("/e.json"));
    watcher.watch(vec![first.clone(), second.clone()]);
    assert!(wait_until(|| book.get(&first).is_some() && book.get(&second).is_some()));
    assert_eq!(fake.count("/shared.png"), 1);
    let servers = book.get(&first).unwrap().servers.clone();
    assert!(servers[0].images.logo.is_some());
    assert_eq!(servers[0].images.logo, servers[1].images.card);
}

#[test]
fn the_watcher_asks_at_once_then_every_interval() {
    let fake = Fake::start();
    fake.set("/d.json", 200, br#"{"format":1}"#);
    let dir = tempfile::tempdir().unwrap();
    let (_book, _cache, watcher) = start(dir.path(), Duration::from_millis(200));
    watcher.watch(vec![fake.url("/d.json")]);
    assert!(wait_until(|| fake.count("/d.json") >= 1));
    assert!(wait_until(|| fake.count("/d.json") >= 3));
}

#[test]
fn a_refused_file_keeps_the_last_good_copy() {
    let fake = Fake::start();
    fake.set("/d.json", 200, br#"{"format":1,"name":"Good"}"#);
    let dir = tempfile::tempdir().unwrap();
    let (book, cache, watcher) = start(dir.path(), Duration::from_millis(200));
    let url = fake.url("/d.json");
    watcher.watch(vec![url.clone()]);
    assert!(wait_until(|| book.get(&url).is_some()));
    fake.set("/d.json", 200, br#"{"format":2,"name":"Bad"}"#);
    assert!(wait_until(|| book.problem(&url).is_some()));
    assert_eq!(book.get(&url).unwrap().servers[0].name.as_deref(), Some("Good"));
    assert_eq!(cache.load_file(&url), Some(br#"{"format":1,"name":"Good"}"#.to_vec()));
}
