use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use alaydriem_servers::{ServersConfig, ServersRuntime, SourceMode};
use amml_api::Area;
use amml_api::testing::FakeGame;
use serde_json::Value;
use servers_core::{AnswerBuilder, Catalog, ServerRecord};
use tempfile::TempDir;

type Routes = Arc<Mutex<HashMap<String, Vec<u8>>>>;

// A loopback http server: each path answers 200 from `routes`, else 404.
struct Fake {
    port: u16,
    routes: Routes,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let routes: Routes = Arc::default();
        let shared = Arc::clone(&routes);
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let routes = Arc::clone(&shared);
                let log = Arc::clone(&log);
                std::thread::spawn(move || {
                    stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
                    let mut buffer = vec![0u8; 4096];
                    let read = stream.read(&mut buffer).unwrap_or(0);
                    let text = String::from_utf8_lossy(&buffer[..read]).to_string();
                    let path = text.split_whitespace().nth(1).unwrap_or("").to_string();
                    log.lock().unwrap().push(path.clone());
                    let found = routes.lock().unwrap().get(&path).cloned();
                    let (status, body) = found.map_or((404, Vec::new()), |body| (200, body));
                    let mut answer =
                        format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())
                            .into_bytes();
                    answer.extend_from_slice(&body);
                    let _ = stream.write_all(&answer);
                });
            }
        });
        Self { port, routes, asked }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn count(&self, path: &str) -> usize {
        self.asked.lock().unwrap().iter().filter(|asked| *asked == path).count()
    }

    fn set(&self, path: &str, body: &str) {
        self.routes.lock().unwrap().insert(path.to_string(), body.as_bytes().to_vec());
    }
}

// One request to the loader's source; the body of the answer as json.
fn ask(source: &str, method: &str, path: &str) -> Value {
    let port: u16 = source.rsplit(':').next().unwrap().parse().unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let request = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 2\r\n\r\n{{}}");
    stream.write_all(request.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out);
    let split = out.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4).unwrap_or(out.len());
    serde_json::from_slice(&out[split..]).unwrap_or(Value::Null)
}

// The titles of the list fab of the Servers tab.
fn names(source: &str) -> Vec<String> {
    let layout = ask(source, "POST", "/api/v1.0/layout/ServerTab");
    let fabs = layout["result"]["layoutStructure"]["body"]["fabs"].as_array().cloned().unwrap_or_default();
    let list = fabs.last().cloned().unwrap_or(Value::Null);
    let experiences = list["pagedExperiences"]["experiences"].as_array().cloned().unwrap_or_default();
    experiences.iter().filter_map(|item| item["title"]["value"].as_str().map(str::to_string)).collect()
}

// Refreshes until `condition` holds, for at most 5 seconds.
fn poll(runtime: &mut ServersRuntime, fake: &FakeGame, mut condition: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        runtime.refresh(&fake.ctx());
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

// A details URL on a loopback port nothing listens on.
fn closed_url(path: &str) -> String {
    let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    format!("http://127.0.0.1:{port}{path}")
}

fn url_config(url: &str) -> ServersConfig {
    let mut config = ServersConfig::default();
    config.source.mode = SourceMode::Url;
    config.source.url = url.into();
    config
}

fn slots() -> Vec<String> {
    (0..Catalog::SLOTS).map(Catalog::slot_id).collect()
}

fn record(name: &str, host: &str) -> ServerRecord {
    ServerRecord {
        name: name.into(),
        host: host.into(),
        port: 19132,
        motd: String::new(),
        description: String::new(),
        background: None,
        logo: None,
        card: None,
        details_url: None,
    }
}

fn game() -> FakeGame {
    let fake = FakeGame::new();
    fake.offer_area(Area::NETWORK_SERVER_LIST);
    fake
}

fn runtime() -> (ServersRuntime, TempDir) {
    let dir = TempDir::new().unwrap();
    let runtime = ServersRuntime::new(dir.path().join("images"), dir.path().join("details"));
    (runtime, dir)
}

#[test]
fn a_list_with_records_sets_the_loopback_base() {
    let fake = game();
    let (mut runtime, _dir) = runtime();

    runtime.apply(&fake.ctx(), &ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() });

    assert!(fake.server_list_source().unwrap().starts_with("http://127.0.0.1:"));
    assert!(
        fake.logs().iter().any(|line| line.starts_with("info source set") && line.contains("base=http://127.0.0.1:"))
    );
    runtime.withdraw(&fake.ctx());
}

#[test]
fn an_empty_list_withdraws_the_source() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    runtime.apply(&ctx, &ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() });

    runtime.apply(&ctx, &ServersConfig::default());

    assert_eq!(fake.server_list_source(), None);
}

#[test]
fn url_mode_never_gives_the_remote_url_to_the_loader() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    runtime.apply(&ctx, &ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() });
    let url = closed_url("/base");
    let mut config = url_config(&url);
    config.servers = vec![record("A", "a.example")];

    runtime.apply(&ctx, &config);

    assert!(fake.server_list_source().unwrap().starts_with("http://127.0.0.1:"));
    assert!(runtime.listening());
    assert_ne!(fake.server_list_source().unwrap(), url);
    assert!(fake.logs().iter().all(|line| !line.contains("source set") || !line.contains(&url)));
    runtime.withdraw(&ctx);
}

#[test]
fn url_mode_serves_the_list_file_through_the_loopback_base() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let list = Fake::start();
    list.set(
        "/list.json",
        r#"[{"format":1,"host":"a.example","port":19132,"name":"Alpha"},{"format":1,"host":"b.example","port":19133,"name":"Bravo"}]"#,
    );

    runtime.apply(&ctx, &url_config(&list.url("/list.json")));

    let source = fake.server_list_source().unwrap();
    assert!(source.starts_with("http://127.0.0.1:"));
    assert_eq!(fake.server_catalog(), Some(slots()));
    assert!(poll(&mut runtime, &fake, || names(&source).len() == 2));
    assert_eq!(names(&source), ["Alpha", "Bravo"]);
    runtime.withdraw(&ctx);
}

#[test]
fn url_mode_without_a_good_copy_shows_no_servers_and_warns_once() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let url = closed_url("/list.json");

    runtime.apply(&ctx, &url_config(&url));

    let warned = |fake: &FakeGame| fake.logs().iter().filter(|line| line.starts_with("warn details not read")).count();
    assert!(poll(&mut runtime, &fake, || warned(&fake) > 0));
    for _ in 0..5 {
        runtime.refresh(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    let source = fake.server_list_source().unwrap();
    assert!(names(&source).is_empty());
    assert_eq!(warned(&fake), 1);
    assert!(fake.logs().iter().any(|line| line.starts_with("warn details not read") && line.contains(&url)));
    runtime.withdraw(&ctx);
}

#[test]
fn a_details_url_fills_empty_fields_in_list_mode() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let details = Fake::start();
    details.set("/a.json", r#"{"format":1,"tagline":"From the file"}"#);
    details.set("/b.json", r#"{"format":1,"tagline":"Ignored"}"#);
    let mut with_details = record("A", "a.example");
    with_details.details_url = Some(details.url("/a.json"));
    let mut typed = record("B", "b.example");
    typed.motd = "Typed".into();
    typed.details_url = Some(details.url("/b.json"));

    runtime.apply(&ctx, &ServersConfig { servers: vec![with_details, typed], ..ServersConfig::default() });

    let source = fake.server_list_source().unwrap();
    let motd = |index: usize| {
        let page = format!("/api/v1.0/layout/{}", AnswerBuilder::detail_page_id(&Catalog::slot_id(index)));
        ask(&source, "GET", &page)["result"]["layoutStructure"]["body"]["fabs"][0]["experiencePdp"]["motds"][0]["value"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert!(poll(&mut runtime, &fake, || motd(0) == "From the file"));
    assert_eq!(motd(1), "Typed");
    runtime.withdraw(&ctx);
}

#[test]
fn switching_modes_keeps_the_slots_and_drops_the_old_servers() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let list = Fake::start();
    list.set("/list.json", r#"[{"format":1,"host":"a.example","port":19132,"name":"Alpha"}]"#);

    runtime.apply(&ctx, &url_config(&list.url("/list.json")));
    let source = fake.server_list_source().unwrap();
    assert!(poll(&mut runtime, &fake, || names(&source) == ["Alpha"]));
    assert_eq!(fake.server_catalog(), Some(slots()));

    runtime.apply(&ctx, &ServersConfig { servers: vec![record("Bravo", "b.example")], ..ServersConfig::default() });
    let source = fake.server_list_source().unwrap();
    assert_eq!(names(&source), ["Bravo"]);
    assert_eq!(fake.server_catalog(), Some(slots()));

    runtime.apply(&ctx, &url_config(&list.url("/list.json")));
    let source = fake.server_list_source().unwrap();
    assert_eq!(fake.server_catalog(), Some(slots()));
    assert!(poll(&mut runtime, &fake, || names(&source) == ["Alpha"]));
    runtime.withdraw(&ctx);
}

#[test]
fn a_loader_without_the_area_refuses_the_source_once() {
    let fake = FakeGame::new();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let config = ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() };

    runtime.apply(&ctx, &config);
    runtime.apply(&ctx, &config);

    assert_eq!(fake.server_list_source(), None);
    assert_eq!(fake.logs().iter().filter(|line| line.starts_with("warn source refused")).count(), 1);
    runtime.withdraw(&ctx);
}

#[test]
fn an_old_config_with_a_banner_key_still_loads() {
    let text = r#"
source {
  mode = "url"
  url  = "https://lists.example.com"
}
servers = [{ name = "A", host = "a.example", port = 25565, motd = "m", description = "d", background = "bg.png", logo = "", card = "" }]
banner = 3
"#;

    let config = ServersConfig::parse(text).unwrap();

    assert_eq!(config.source.mode, SourceMode::Url);
    assert_eq!(config.servers[0].port, 25565);
    assert_eq!(config.servers[0].background.as_deref(), Some("bg.png"));
    assert_eq!(config.servers[0].logo, None);
}

#[test]
fn list_mode_puts_every_slot_id_in_the_game_catalog_and_switching_off_keeps_them() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();

    runtime.apply(&ctx, &ServersConfig::default());

    let slots = slots();
    assert_eq!(fake.server_catalog(), Some(slots.clone()));
    assert!(runtime.catalog_held());
    runtime.apply(&ctx, &ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() });
    runtime.withdraw(&ctx);
    assert_eq!(fake.server_list_source(), None);
    assert_eq!(fake.server_catalog(), Some(slots));
}

#[test]
fn a_loader_without_the_catalog_leaves_the_slots_out_with_one_warning() {
    let fake = FakeGame::new();
    let (mut runtime, _dir) = runtime();

    runtime.apply(&fake.ctx(), &ServersConfig::default());

    assert!(!runtime.catalog_held());
    assert!(fake.logs().iter().any(|line| line.contains("game catalog not changed")));
}

#[test]
fn a_url_that_fails_with_two_different_reasons_warns_once() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let details = Fake::start();
    let mut first = record("A", "a.example");
    first.details_url = Some(details.url("/a.json"));
    let mut second = record("B", "b.example");
    second.details_url = Some(details.url("/b.json"));
    let warned = |fake: &FakeGame, path: &str| {
        fake.logs().iter().filter(|line| line.starts_with("warn details not read") && line.contains(path)).count()
    };

    runtime.apply(&ctx, &ServersConfig { servers: vec![first.clone()], ..ServersConfig::default() });
    assert!(poll(&mut runtime, &fake, || warned(&fake, "/a.json") == 1));
    details.set("/a.json", "not json");
    runtime.apply(&ctx, &ServersConfig { servers: vec![first, second], ..ServersConfig::default() });

    assert!(poll(&mut runtime, &fake, || warned(&fake, "/b.json") == 1));
    for _ in 0..5 {
        runtime.refresh(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(details.count("/a.json") >= 2);
    assert_eq!(warned(&fake, "/a.json"), 1);
    runtime.withdraw(&ctx);
}

#[test]
fn reordering_servers_does_not_fetch_the_details_again() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let details = Fake::start();
    details.set("/a.json", r#"{"format":1,"tagline":"One"}"#);
    details.set("/b.json", r#"{"format":1,"tagline":"Two"}"#);
    let mut first = record("A", "a.example");
    first.details_url = Some(details.url("/a.json"));
    let mut second = record("B", "b.example");
    second.details_url = Some(details.url("/b.json"));

    runtime.apply(&ctx, &ServersConfig { servers: vec![first.clone(), second.clone()], ..ServersConfig::default() });
    assert!(poll(&mut runtime, &fake, || details.count("/a.json") == 1 && details.count("/b.json") == 1));
    runtime.apply(&ctx, &ServersConfig { servers: vec![second, first], ..ServersConfig::default() });
    for _ in 0..10 {
        runtime.refresh(&ctx);
        std::thread::sleep(Duration::from_millis(30));
    }

    assert_eq!((details.count("/a.json"), details.count("/b.json")), (1, 1));
    runtime.withdraw(&ctx);
}

#[test]
fn refused_items_of_a_list_file_are_reported_once() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    let list = Fake::start();
    list.set(
        "/list.json",
        r#"[{"format":1,"host":"a.example","port":19132,"name":"Alpha"},{"format":2,"host":"b.example","port":19133,"name":"Bravo"}]"#,
    );
    let url = list.url("/list.json");
    let warned = |fake: &FakeGame| fake.logs().iter().filter(|line| line.starts_with("warn servers refused")).count();

    runtime.apply(&ctx, &url_config(&url));

    let source = fake.server_list_source().unwrap();
    assert!(poll(&mut runtime, &fake, || names(&source) == ["Alpha"]));
    for _ in 0..5 {
        runtime.refresh(&ctx);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(warned(&fake), 1);
    assert!(
        fake.logs()
            .iter()
            .any(|line| line.starts_with("warn servers refused") && line.contains("refused=1") && line.contains(&url))
    );
    runtime.withdraw(&ctx);
}

fn listed() -> ServersConfig {
    ServersConfig { servers: vec![record("A", "a.example")], ..ServersConfig::default() }
}

#[test]
fn apply_routes_the_main_menu_by_default() {
    let fake = game();
    let (mut runtime, _dir) = runtime();

    runtime.apply(&fake.ctx(), &listed());

    assert!(fake.main_menu());
    runtime.withdraw(&fake.ctx());
}

#[test]
fn apply_with_main_menu_off_leaves_it_to_microsoft() {
    let fake = game();
    let (mut runtime, _dir) = runtime();

    runtime.apply(&fake.ctx(), &ServersConfig { main_menu: false, ..listed() });

    assert!(fake.server_list_source().is_some());
    assert!(!fake.main_menu());
    runtime.withdraw(&fake.ctx());
}

#[test]
fn turning_the_main_menu_off_and_on_follows_live() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    runtime.apply(&ctx, &listed());

    runtime.apply(&ctx, &ServersConfig { main_menu: false, ..listed() });
    assert!(!fake.main_menu());
    runtime.apply(&ctx, &listed());
    assert!(fake.main_menu());
    runtime.withdraw(&ctx);
    assert!(!fake.main_menu());
}

#[test]
fn a_new_source_gets_the_main_menu_again() {
    let fake = game();
    let (mut runtime, _dir) = runtime();
    let ctx = fake.ctx();
    runtime.apply(&ctx, &listed());
    runtime.apply(&ctx, &ServersConfig::default());
    assert!(!fake.main_menu());

    runtime.apply(&ctx, &listed());

    assert!(fake.main_menu());
    runtime.withdraw(&ctx);
}
