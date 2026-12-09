// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use servers_core::{FetchError, HttpFetcher};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

fn response(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len())
        .into_bytes();
    out.extend_from_slice(body);
    out
}

// A plain http server on a loopback port. It answers each connection with `answer(path)` and stops after
// `connections` of them or after five seconds. It gives back the paths it was asked for.
fn serve(connections: usize, answer: fn(&str) -> Vec<u8>) -> (u16, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut paths = Vec::new();
        let start = Instant::now();
        while paths.len() < connections && start.elapsed() < Duration::from_secs(5) {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut request = vec![0u8; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let text = String::from_utf8_lossy(&request[..read]).to_string();
            let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
            let _ = stream.write_all(&answer(&path));
            paths.push(path);
        }
        paths
    });
    (port, handle)
}

fn fetcher() -> HttpFetcher {
    HttpFetcher::new(Duration::from_secs(3), Duration::from_secs(3))
}

fn url(port: u16, path: &str) -> String {
    format!("http://127.0.0.1:{port}{path}")
}

#[test]
fn a_file_is_fetched_over_http() {
    let (port, server) = serve(1, |_| response("200 OK", "", b"hello details"));
    let body = fetcher().fetch(&url(port, "/a.json"), HttpFetcher::MAX_DETAILS);
    server.join().unwrap();
    assert_eq!(body, Ok(b"hello details".to_vec()));
}

#[test]
fn a_redirect_is_followed() {
    let (port, server) = serve(2, |path| match path {
        "/a" => response("302 Found", "Location: /b\r\n", b""),
        _ => response("200 OK", "", b"from b"),
    });
    let body = fetcher().fetch(&url(port, "/a"), HttpFetcher::MAX_DETAILS);
    let paths = server.join().unwrap();
    assert_eq!(body, Ok(b"from b".to_vec()));
    assert_eq!(paths, vec!["/a".to_string(), "/b".to_string()]);
}

#[test]
fn more_than_three_redirects_fail() {
    let (port, server) = serve(4, |_| response("302 Found", "Location: /again\r\n", b""));
    let start = Instant::now();
    let result = fetcher().fetch(&url(port, "/start"), HttpFetcher::MAX_DETAILS);
    let elapsed = start.elapsed();
    let paths = server.join().unwrap();
    assert!(matches!(result, Err(FetchError::Network(_))));
    assert!(elapsed < Duration::from_secs(3));
    // The first request and three redirects, no more.
    assert_eq!(paths.len(), 4);
}

#[test]
fn an_answer_over_the_cap_is_too_large() {
    let (port, server) = serve(2, |_| response("200 OK", "", b"12345678901"));
    let over = fetcher().fetch(&url(port, "/"), 10);
    let exact = fetcher().fetch(&url(port, "/"), 11);
    server.join().unwrap();
    assert_eq!(over, Err(FetchError::TooLarge));
    assert_eq!(exact, Ok(b"12345678901".to_vec()));
}

#[test]
fn a_non_200_status_is_an_error() {
    let (port, server) = serve(1, |_| response("404 Not Found", "", b"missing"));
    let result = fetcher().fetch(&url(port, "/"), HttpFetcher::MAX_DETAILS);
    server.join().unwrap();
    assert_eq!(result, Err(FetchError::Status(404)));
}

#[test]
fn an_image_that_is_not_png_or_jpeg_or_too_large_is_refused() {
    let (port, server) = serve(5, |path| match path {
        "/html" => response("200 OK", "", b"<html></html>"),
        "/png" => response("200 OK", "", PNG),
        "/jpg" => response("200 OK", "", JPEG),
        "/exact" => {
            let mut exact = PNG.to_vec();
            exact.resize(10 * 1024 * 1024, 0);
            response("200 OK", "", &exact)
        }
        _ => {
            let mut big = PNG.to_vec();
            big.resize(10 * 1024 * 1024 + 1, 0);
            response("200 OK", "", &big)
        }
    });
    let fetcher = fetcher();
    assert_eq!(fetcher.fetch_image(&url(port, "/html")), Err(FetchError::NotImage));
    let png = fetcher.fetch_image(&url(port, "/png")).unwrap();
    assert_eq!((png.extension, png.bytes), ("png", PNG.to_vec()));
    let jpg = fetcher.fetch_image(&url(port, "/jpg")).unwrap();
    assert_eq!((jpg.extension, jpg.bytes), ("jpg", JPEG.to_vec()));
    assert_eq!(fetcher.fetch_image(&url(port, "/exact")).unwrap().bytes.len(), 10 * 1024 * 1024);
    assert_eq!(fetcher.fetch_image(&url(port, "/big")), Err(FetchError::TooLarge));
    server.join().unwrap();
}

#[test]
fn only_http_and_https_urls_are_fetched() {
    let fetcher = fetcher();
    assert_eq!(fetcher.fetch("file:///c:/x", 10), Err(FetchError::BadUrl));
    assert_eq!(fetcher.fetch("ftp://x", 10), Err(FetchError::BadUrl));
}

// Answers two connections with a PNG whose body arrives in five pieces over about one second.
fn serve_slowly() -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut body = PNG.to_vec();
        body.resize(5000, 0);
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![0u8; 4096];
            let _ = stream.read(&mut request);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes());
            for piece in body.chunks(1000) {
                if stream.write_all(piece).is_err() {
                    break;
                }
                let _ = stream.flush();
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    });
    (port, handle)
}

#[test]
fn an_image_has_its_own_longer_time_limit() {
    let (port, server) = serve_slowly();
    let fetcher = HttpFetcher::new(Duration::from_millis(500), Duration::from_secs(3));

    let file = fetcher.fetch(&url(port, "/slow"), HttpFetcher::MAX_DETAILS);
    let image = fetcher.fetch_image(&url(port, "/slow"));

    server.join().unwrap();
    assert!(matches!(file, Err(FetchError::Network(_))));
    assert_eq!(image.unwrap().bytes.len(), 5000);
}
