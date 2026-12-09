// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::Duration;

use servers_core::{ServerStatus, StatusProbe};

// A plain http server on a loopback port for two connections, the https try and the http one. It answers
// `answer` to both and gives back the last request it read.
fn serve(answer: &'static str) -> (u16, JoinHandle<String>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut last = String::new();
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = vec![0u8; 2048];
            let read = stream.read(&mut request).unwrap_or(0);
            let _ = stream.write_all(answer.as_bytes());
            last = String::from_utf8_lossy(&request[..read]).to_string();
        }
        last
    });
    (port, handle)
}

fn probe() -> StatusProbe {
    StatusProbe::new(Duration::from_secs(2))
}

#[test]
fn a_plain_http_server_is_asked_over_http_after_https_fails() {
    let body = r#"{"name":"Truly Bedrock Season 8","protocol":2259,"version":"1.26.70","level":"TBS8","players":2,"maxPlayers":50,"gameType":0}"#;
    let answer = Box::leak(
        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
            .into_boxed_str(),
    );
    let (port, server) = serve(answer);
    let status = probe().fetch("127.0.0.1", port);
    let request = server.join().unwrap();
    assert!(request.starts_with("GET /v1/join HTTP/1.0\r\n"));
    let expected =
        ServerStatus { name: "Truly Bedrock Season 8".into(), version: "1.26.70".into(), players: 2, max_players: 50 };
    assert_eq!(status, Some(expected));
}

#[test]
fn an_https_only_server_or_a_body_without_a_name_gives_no_status() {
    let (port, server) = serve(
        "HTTP/1.0 400 Bad Request\r\nContent-Length: 48\r\n\r\nClient sent an HTTP request to an HTTPS server.\n",
    );
    assert_eq!(probe().fetch("127.0.0.1", port), None);
    server.join().unwrap();
    let (port, server) = serve("HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\n{\"players\":1}");
    assert_eq!(probe().fetch("127.0.0.1", port), None);
    server.join().unwrap();
    let (port, server) = serve("HTTP/1.1 200 OK\r\n\r\nnot json");
    assert_eq!(probe().fetch("127.0.0.1", port), None);
    server.join().unwrap();
}

#[test]
fn nothing_listening_gives_no_status() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    assert_eq!(probe().fetch("127.0.0.1", port), None);
    assert_eq!(probe().fetch("", 1), None);
}
