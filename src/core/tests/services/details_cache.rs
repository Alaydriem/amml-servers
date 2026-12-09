// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use servers_core::{DetailsCache, FetchedImage};

#[test]
fn a_file_round_trips_through_the_cache_by_url() {
    let dir = tempfile::tempdir().unwrap();
    let cache = DetailsCache::new(dir.path().join("cache"));
    cache.store_file("http://a.example/d.json", b"{\"format\":1}");
    assert_eq!(cache.load_file("http://a.example/d.json"), Some(b"{\"format\":1}".to_vec()));
    assert_eq!(cache.load_file("http://b.example/d.json"), None);
}

#[test]
fn an_image_is_stored_under_a_file_name_and_found_again_by_url() {
    let dir = tempfile::tempdir().unwrap();
    let cache = DetailsCache::new(dir.path().to_path_buf());
    let image = FetchedImage { bytes: vec![1, 2, 3], extension: "jpg" };
    let name = cache.store_image("http://a.example/logo", &image).unwrap();
    assert!(name.ends_with(".jpg"));
    assert_eq!(std::fs::read(cache.dir().join(&name)).unwrap(), vec![1, 2, 3]);
    assert_eq!(cache.cached_image("http://a.example/logo"), Some(name));
    assert_eq!(cache.cached_image("http://a.example/other"), None);
}

#[test]
fn a_cache_that_cannot_be_written_gives_none() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("file");
    std::fs::write(&blocker, b"x").unwrap();
    let cache = DetailsCache::new(blocker.join("inside"));
    cache.store_file("http://a.example/d.json", b"{}");
    assert_eq!(cache.load_file("http://a.example/d.json"), None);
    assert_eq!(cache.store_image("http://a.example/i", &FetchedImage { bytes: vec![1], extension: "png" }), None);
}
