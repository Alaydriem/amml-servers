// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use servers_core::{AnswerBuilder, Catalog, LocalServer, ServerRecord, ServerStatus};
use tempfile::TempDir;

fn record(name: &str, host: &str, port: u16) -> ServerRecord {
    ServerRecord {
        name: name.into(),
        host: host.into(),
        port,
        motd: "m".into(),
        description: "d".into(),
        background: None,
        logo: None,
        card: None,
        details_url: None,
    }
}

fn catalog(server: &LocalServer, records: Vec<ServerRecord>) -> Catalog {
    Catalog::new(records, server.base())
}

fn start() -> (LocalServer, TempDir) {
    let dir = TempDir::new().unwrap();
    let server = LocalServer::start(dir.path().to_path_buf(), dir.path().join("fetched")).unwrap();
    (server, dir)
}

fn port(server: &LocalServer) -> u16 {
    server.base().rsplit(':').next().unwrap().parse().unwrap()
}

fn raw(port: u16, request: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let _ = stream.write_all(request);
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out);
    out
}

fn send(server: &LocalServer, method: &str, target: &str, body: &str) -> (u16, String, Vec<u8>) {
    let request = format!(
        "{method} {target} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let out = raw(port(server), request.as_bytes());
    let split = out.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4).unwrap_or(out.len());
    let head = String::from_utf8_lossy(&out[..split]).to_string();
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    (status, head, out[split..].to_vec())
}

fn json(body: &[u8]) -> serde_json::Value {
    serde_json::from_slice(body).unwrap()
}

#[test]
fn local_server_serves_the_layout_as_json() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "play.example.net", 19132)]));
    let (status, head, body) = send(&server, "POST", "/api/v1.0/layout/ServerTab?x=1", "{}");
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("content-type: application/json"));
    assert!(head.to_lowercase().contains("connection: close"));
    assert!(head.to_lowercase().contains(&format!("content-length: {}", body.len())));
    assert_eq!(json(&body)["result"]["layoutStructure"]["body"]["fabs"].as_array().unwrap().len(), 2);
}

#[test]
fn local_server_serves_blob_fabs_join_and_player_counts() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "play.example.net", 19132)]));
    let id = Catalog::slot_id(0);
    let (status, _, body) = send(&server, "POST", "/api/v2.0/discovery/blob/client", "{\"a\":1}");
    assert_eq!(status, 200);
    assert_eq!(json(&body)["data"]["Count"], 16);
    let (status, _, body) = send(&server, "GET", "/api/v2.0/dataquery/playercounts?x=y", "");
    assert_eq!(status, 200);
    assert!(json(&body)["result"].is_array());
    let (status, _, body) =
        send(&server, "POST", "/api/v1.0/layout/fabs?ids=nothing,PortalsAllServersStaticPreFab", "");
    assert_eq!(status, 200);
    assert_eq!(json(&body)["result"]["fabs"].as_array().unwrap().len(), 1);
    let join = format!("{{\"experienceId\":\"{id}\",\"pingRegions\":{{}}}}");
    let (status, _, body) = send(&server, "POST", "/api/v2.0/join/experience", &join);
    assert_eq!(status, 200);
    assert_eq!(json(&body)["result"]["ipV4Address"], "play.example.net");
}

#[test]
fn local_server_serves_the_detail_page_of_a_listed_server() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "play.example.net", 19132)]));
    let id = Catalog::slot_id(0);
    let target = format!("/api/v1.0/layout/{}", AnswerBuilder::detail_page_id(&id));
    let (status, _, body) = send(&server, "POST", &target, "");
    assert_eq!(status, 200);
    let fab = &json(&body)["result"]["layoutStructure"]["body"]["fabs"][0];
    assert_eq!(fab["experiencePdp"]["experienceId"], id.as_str());
    let (status, _, _) = send(&server, "POST", "/api/v1.0/layout/mcd_experiencepdp_nope_x", "");
    assert_eq!(status, 404);
}

#[test]
fn local_server_serves_an_image_from_the_images_folder() {
    let (server, dir) = start();
    std::fs::write(dir.path().join("a.png"), b"PNGDATA").unwrap();
    std::fs::write(dir.path().join("b.JPG"), b"JPGDATA").unwrap();
    std::fs::write(dir.path().join("c.txt"), b"x").unwrap();
    let (status, head, body) = send(&server, "GET", "/img/a.png?height=10&width=20", "");
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("content-type: image/png"));
    assert_eq!(body, b"PNGDATA");
    let (status, head, _) = send(&server, "GET", "/img/b.JPG", "");
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("content-type: image/jpeg"));
    let (status, _, _) = send(&server, "GET", "/img/c.txt", "");
    assert_eq!(status, 404);
    let (status, _, _) = send(&server, "GET", "/img/missing.png", "");
    assert_eq!(status, 404);
}

#[test]
fn a_fetched_image_is_served() {
    let (server, dir) = start();
    let fetched = dir.path().join("fetched");
    std::fs::create_dir_all(&fetched).unwrap();
    std::fs::write(fetched.join("a.png"), b"FETCHED").unwrap();
    std::fs::write(dir.path().join("a.png"), b"PLAYER").unwrap();
    let (status, head, body) = send(&server, "GET", "/fetched/a.png", "");
    assert_eq!(status, 200);
    assert!(head.to_lowercase().contains("content-type: image/png"));
    assert_eq!(body, b"FETCHED");
    let (status, _, _) = send(&server, "GET", "/fetched/missing.png", "");
    assert_eq!(status, 404);
}

#[test]
fn a_fetched_name_with_a_path_is_refused() {
    let (server, dir) = start();
    let fetched = dir.path().join("fetched");
    std::fs::create_dir_all(&fetched).unwrap();
    std::fs::write(dir.path().join("x.png"), b"SECRET").unwrap();
    for target in ["/fetched/..%2Fx.png", "/fetched/../x.png", "/fetched/..%5Cx.png", "/fetched/sub/a.png"] {
        let (status, _, body) = send(&server, "GET", target, "");
        assert_eq!(status, 404, "{target}");
        assert!(!body.windows(6).any(|w| w == b"SECRET"));
    }
}

#[test]
fn local_server_refuses_a_path_outside_the_images_folder() {
    let (server, dir) = start();
    let outside: PathBuf = dir.path().parent().unwrap().join("local_server_secret.png");
    std::fs::write(&outside, b"SECRET").unwrap();
    std::fs::write(dir.path().join("config.hcl"), b"x").unwrap();
    for target in [
        "/img/..%2Fconfig.hcl",
        "/img/../x",
        "/img/..%2flocal_server_secret.png",
        "/img/..%5Clocal_server_secret.png",
        "/img/..\\local_server_secret.png",
        "/img/%2e%2e/local_server_secret.png",
        "/img/C:%5Cwindows%5Cwin.ini",
        "/img/a%00.png",
        "/img/sub/a.png",
        "/img/a%0d%0a.png",
    ] {
        let (status, _, body) = send(&server, "GET", target, "");
        assert_eq!(status, 404, "{target}");
        assert!(!body.windows(6).any(|w| w == b"SECRET"));
    }
    let _ = std::fs::remove_file(outside);
}

#[test]
fn local_server_refuses_windows_device_names() {
    let (server, _dir) = start();
    for target in
        ["/img/CON.png", "/img/nul.jpg", "/img/Com1.png", "/img/lpt9.jpeg", "/img/aux.tar.png", "/img/PRN.png"]
    {
        let (status, _, _) = send(&server, "GET", target, "");
        assert_eq!(status, 404, "{target}");
    }
}

#[test]
fn local_server_a_join_for_an_unknown_id_is_404() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "play.example.net", 19132)]));
    let (status, _, _) = send(&server, "POST", "/api/v2.0/join/experience", "{\"experienceId\":\"nope\"}");
    assert_eq!(status, 404);
    let (status, _, _) = send(&server, "POST", "/api/v2.0/join/experience", "{}");
    assert_eq!(status, 404);
}

#[test]
fn local_server_unknown_paths_are_404() {
    let (server, _dir) = start();
    let (status, _, _) = send(&server, "GET", "/nothing", "");
    assert_eq!(status, 404);
}

#[test]
fn local_server_a_malformed_request_gets_400_and_the_server_keeps_answering() {
    let (server, _dir) = start();
    let out = raw(port(&server), b"NOT A REQUEST\r\n\r\n");
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 400"));
    let out = raw(port(&server), b"GET /x HTTP/1.1\r\nBadHeaderNoColon\r\n\r\n");
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 400"));
    let out = raw(port(&server), b"POST /x HTTP/1.1\r\nContent-Length: abc\r\n\r\n");
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 400"));
    let out = raw(port(&server), &[0xff, 0xfe, b'\r', b'\n', b'\r', b'\n']);
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 400"));
    let (status, _, _) = send(&server, "POST", "/api/v2.0/dataquery/playercounts", "");
    assert_eq!(status, 200);
}

#[test]
fn local_server_an_oversized_request_is_dropped_and_the_server_keeps_answering() {
    let (server, _dir) = start();
    let mut request = b"POST /x HTTP/1.1\r\nX-Pad: ".to_vec();
    request.extend(std::iter::repeat_n(b'a', 70 * 1024));
    request.extend_from_slice(b"\r\n\r\n");
    let out = raw(port(&server), &request);
    assert!(!String::from_utf8_lossy(&out).starts_with("HTTP/1.1 200"));
    let big = format!("POST /x HTTP/1.1\r\nContent-Length: {}\r\n\r\n", 70 * 1024);
    let out = raw(port(&server), big.as_bytes());
    assert!(!String::from_utf8_lossy(&out).starts_with("HTTP/1.1 200"));
    let (status, _, _) = send(&server, "POST", "/api/v2.0/dataquery/playercounts", "");
    assert_eq!(status, 200);
    assert!(server.failed_requests() >= 1);
}

#[test]
fn local_server_a_slow_client_is_dropped_after_the_read_timeout() {
    let dir = TempDir::new().unwrap();
    let server = LocalServer::start_with_timeout(
        dir.path().to_path_buf(),
        dir.path().join("fetched"),
        Duration::from_millis(300),
    )
    .unwrap();
    let mut slow = TcpStream::connect(("127.0.0.1", port(&server))).unwrap();
    slow.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    slow.write_all(b"GET /x HTTP/1.1\r\n").unwrap();
    let mut out = Vec::new();
    let _ = slow.read_to_end(&mut out);
    assert!(!String::from_utf8_lossy(&out).starts_with("HTTP/1.1 200"));
    let (status, _, _) = send(&server, "POST", "/api/v2.0/dataquery/playercounts", "");
    assert_eq!(status, 200);
}

#[test]
fn local_server_many_idle_connections_do_not_stop_it_answering_afterwards() {
    let dir = TempDir::new().unwrap();
    let server = LocalServer::start_with_timeout(
        dir.path().to_path_buf(),
        dir.path().join("fetched"),
        Duration::from_millis(500),
    )
    .unwrap();
    let idle: Vec<TcpStream> = (0..40).filter_map(|_| TcpStream::connect(("127.0.0.1", port(&server))).ok()).collect();
    assert_eq!(idle.len(), 40);
    drop(idle);
    std::thread::sleep(Duration::from_millis(800));
    let (status, _, _) = send(&server, "POST", "/api/v2.0/dataquery/playercounts", "");
    assert_eq!(status, 200);
}

#[test]
fn local_server_replace_changes_the_next_answer() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "a.example.net", 1)]));
    let cards = |body: &[u8]| {
        json(body)["result"]["layoutStructure"]["body"]["fabs"][1]["pagedExperiences"]["experiences"]
            .as_array()
            .unwrap()
            .len()
    };
    let (_, _, body) = send(&server, "POST", "/api/v1.0/layout/ServerTab", "{}");
    assert_eq!(cards(&body), 1);
    server.replace(catalog(&server, vec![record("One", "a.example.net", 1), record("Two", "b.example.net", 2)]));
    let (_, _, body) = send(&server, "POST", "/api/v1.0/layout/ServerTab", "{}");
    assert_eq!(cards(&body), 2);
}

#[test]
fn local_server_a_recorded_status_shows_in_the_next_answer() {
    let (server, _dir) = start();
    let mut bare = record("One", "a.example.net", 1);
    bare.motd = String::new();
    server.replace(catalog(&server, vec![bare]));
    let card = |body: &[u8]| {
        json(body)["result"]["layoutStructure"]["body"]["fabs"][1]["pagedExperiences"]["experiences"][0]["listing"]
            ["motd"]["value"]
            .clone()
    };
    let (_, _, body) = send(&server, "POST", "/api/v1.0/layout/ServerTab", "{}");
    assert_eq!(card(&body), "");
    let status = ServerStatus { name: "Named".into(), version: "1.26.70".into(), players: 0, max_players: 10 };
    server.statuses().record("a.example.net", 1, status);
    let (_, _, body) = send(&server, "POST", "/api/v1.0/layout/ServerTab", "{}");
    assert_eq!(card(&body), "Named · 0 / 10 online");
}

#[test]
fn local_server_drop_stops_the_listener() {
    let (server, _dir) = start();
    let p = port(&server);
    assert!(TcpStream::connect(("127.0.0.1", p)).is_ok());
    drop(server);
    assert!(TcpStream::connect(("127.0.0.1", p)).is_err());
}

#[test]
fn local_server_base_is_a_loopback_url() {
    let (server, _dir) = start();
    assert!(server.base().starts_with("http://127.0.0.1:"));
}

#[test]
fn local_server_drop_returns_within_a_second() {
    let (server, _dir) = start();
    let started = std::time::Instant::now();

    drop(server);

    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn local_server_a_trickling_client_is_dropped_at_the_total_deadline_while_others_are_served() {
    let dir = TempDir::new().unwrap();
    let server = LocalServer::start_with_timeout(
        dir.path().to_path_buf(),
        dir.path().join("fetched"),
        Duration::from_millis(600),
    )
    .unwrap();
    let mut slow = TcpStream::connect(("127.0.0.1", port(&server))).unwrap();
    let started = std::time::Instant::now();
    let trickle = std::thread::spawn(move || {
        // A byte every 200 ms never hits a per-read timeout of 600 ms
        for byte in b"GET /x HTTP/1.1\r\nHost: a\r\nX: ".iter() {
            if slow.write_all(&[*byte]).is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        slow.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut out = Vec::new();
        let _ = slow.read_to_end(&mut out);
        out
    });

    let (status, _, _) = send(&server, "POST", "/api/v2.0/dataquery/playercounts", "");
    let out = trickle.join().unwrap();

    assert_eq!(status, 200);
    assert!(!String::from_utf8_lossy(&out).starts_with("HTTP/1.1 200"));
    assert!(started.elapsed() < Duration::from_millis(1800));
    assert!(server.failed_requests() >= 1);
}

#[test]
fn main_menu_path_answers_the_layout() {
    let (server, _dir) = start();
    server.replace(catalog(&server, vec![record("One", "play.example.net", 19132)]));
    let (status, _, body) = send(&server, "POST", "/api/v1.0/layout/MainMenu?x=1", "{}");
    assert_eq!(status, 200);
    assert_eq!(json(&body)["result"]["layoutStructure"]["body"]["fabs"][0]["$type"], "TileListFab");
}
