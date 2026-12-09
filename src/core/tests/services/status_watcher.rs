// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use servers_core::{StatusBook, StatusProbe, StatusWatcher};

// A plain http status server that answers every connection with `players` taken from the counter.
fn status_server(players: Arc<AtomicUsize>) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut request = vec![0u8; 2048];
            let _ = stream.read(&mut request);
            let body = format!(
                r#"{{"name":"Fake","version":"1.26.70","players":{},"maxPlayers":9}}"#,
                players.load(Ordering::SeqCst)
            );
            let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            let _ = stream.write_all(answer.as_bytes());
        }
    });
    port
}

fn wait_for(book: &StatusBook, port: u16, players: u32) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if book.get("127.0.0.1", port).is_some_and(|status| status.players == players) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn the_watcher_asks_at_once_then_again_every_interval() {
    let players = Arc::new(AtomicUsize::new(3));
    let port = status_server(Arc::clone(&players));
    let book = StatusBook::new();
    let probe = StatusProbe::new(Duration::from_secs(1));
    let watcher = StatusWatcher::start(book.clone(), probe, Duration::from_millis(300)).unwrap();
    watcher.watch(vec![("127.0.0.1".into(), port)]);
    assert!(wait_for(&book, port, 3));
    players.store(7, Ordering::SeqCst);
    assert!(wait_for(&book, port, 7));
}

#[test]
fn a_new_list_is_asked_at_once_without_waiting_for_the_interval() {
    let port = status_server(Arc::new(AtomicUsize::new(1)));
    let book = StatusBook::new();
    let watcher =
        StatusWatcher::start(book.clone(), StatusProbe::new(Duration::from_secs(1)), Duration::from_secs(3600))
            .unwrap();
    std::thread::sleep(Duration::from_millis(50));
    watcher.watch(vec![("127.0.0.1".into(), port)]);
    assert!(wait_for(&book, port, 1));
}
