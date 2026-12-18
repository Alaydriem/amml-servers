use alaydriem_servers::{ServersConfig, ServersMod, SourceMode};
use amm_client::link::LinkUses;
use amm_client::test_support::FakeTable;
use amm_core::services::DescriptorChecker;
use amm_core::services::settings::SchemaChecker;
use amm_core::structs::descriptor::{EnumStyle, FieldKind, ShowWhen, TextFormat};
use amm_core::structs::event::ModEvent;
use amm_core::structs::settings::HclDocument;
use amml_api::amml_abi::AmmlDirKind;
use amml_api::amml_abi::{ClientTick, ProviderGone, ProviderReady};
use amml_api::testing::FakeGame;
use amml_api::{AmmlMod, Area};
use servers_core::ServerRecord;
use std::io::{Read, Write};
use std::net::TcpStream;

const MANIFEST: &str = include_str!("../amml.hcl");

fn tick(fake: &FakeGame) {
    fake.raise_with_client(&mut ClientTick { header: FakeGame::header::<ClientTick>() });
}

#[test]
fn enable_listens_and_logs_the_first_tick() {
    let fake = FakeGame::new();
    fake.offer_area(Area::NETWORK_SERVER_LIST);
    fake.offer::<ClientTick>();
    fake.offer::<ProviderReady>();
    fake.offer::<ProviderGone>();
    fake.offer_area(Area::INPUT_LEASE);
    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();
    fake.open_gate();

    tick(&fake);
    tick(&fake);

    assert_eq!(fake.logs().iter().filter(|line| line.as_str() == "info first tick").count(), 1);
}

#[test]
fn link_uses_are_complete() {
    assert_eq!(LinkUses::check(&ServersMod::USES), Ok(()));
}

#[test]
fn the_manifest_uses_block_is_the_uses_of_the_mod() {
    let manifest = MANIFEST.replace("\r\n", "\n");

    assert_eq!(manifest.matches(&ServersMod::USES.to_hcl()).count(), 1);
    assert_eq!(ServersMod::USES.write_into(&manifest), manifest);
}

#[test]
fn the_manifest_writer_keeps_a_crlf_manifest_and_adds_no_second_block() {
    let crlf = MANIFEST.replace("\r\n", "\n").replace('\n', "\r\n");

    let once = ServersMod::USES.write_into(&crlf);
    let twice = ServersMod::USES.write_into(&once);

    assert_eq!(once, crlf);
    assert_eq!(twice, crlf);
    assert_eq!(twice.matches("\nuses {\r\n").count(), 1);
}

#[test]
fn the_settings_are_read_again_after_the_panel_changed_them() {
    let fake = FakeTable::game();
    fake.offer::<ClientTick>();
    fake.offer_area(Area::NETWORK_SERVER_LIST);
    FakeTable::provide(&fake.ctx()).unwrap();
    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();
    fake.open_gate();
    let reads = || FakeTable::calls().iter().filter(|call| **call == "config_document").count();

    tick(&fake);
    tick(&fake);
    let first = reads();
    FakeTable::push_event(ModEvent::SettingsChanged { paths: 1 });
    tick(&fake);
    tick(&fake);

    assert_eq!((first, reads()), (1, 2));
    fake.disable::<ServersMod>();
}

const ONE_SERVER: &str = r#"
servers = [{ name = "Alpha", host = "alpha.example", port = 19132, motd = "m", description = "d", background = "", logo = "", card = "" }]
"#;

const OTHER_SERVER: &str = r#"
servers = [{ name = "Bravo", host = "bravo.example", port = 19133, motd = "m", description = "d", background = "", logo = "", card = "" }]
"#;

// A fake loader with the network area, a config folder holding `config`, and the manager tables.
fn rig(config: Option<&str>) -> (FakeGame, tempfile::TempDir) {
    let fake = FakeTable::game();
    fake.offer::<ClientTick>();
    fake.offer_area(Area::NETWORK_SERVER_LIST);
    let dir = tempfile::tempdir().unwrap();
    if let Some(text) = config {
        std::fs::write(dir.path().join("config.hcl"), text).unwrap();
    }
    fake.set_dir(AmmlDirKind::CONFIG, dir.path().to_str().unwrap());
    FakeTable::set_config(config.unwrap_or(""));
    FakeTable::provide(&fake.ctx()).unwrap();
    (fake, dir)
}

fn get(base: &str, path: &str) -> String {
    let addr = base.trim_start_matches("http://");
    let mut stream = TcpStream::connect(addr).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn enable_reads_config_hcl_and_sets_the_source_before_the_gate() {
    // No `open_gate` and no manager tables: the time before the first frame
    let fake = FakeGame::new();
    fake.offer::<ClientTick>();
    fake.offer::<ProviderReady>();
    fake.offer::<ProviderGone>();
    fake.offer_area(Area::INPUT_LEASE);
    fake.offer_area(Area::NETWORK_SERVER_LIST);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("config.hcl"), ONE_SERVER).unwrap();
    fake.set_dir(AmmlDirKind::CONFIG, dir.path().to_str().unwrap());

    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();

    let base = fake.server_list_source().unwrap();
    assert!(base.starts_with("http://127.0.0.1:"));
    let r = get(&base, "/api/v1.0/layout/ServerTab");
    assert!(r.contains("Alpha"), "{r}");
    fake.disable::<ServersMod>();
}

#[test]
fn an_empty_list_withdraws_the_source() {
    let (fake, _dir) = rig(Some("servers = []\n"));

    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();

    assert_eq!(fake.server_list_source(), None);
    fake.disable::<ServersMod>();
}

#[test]
fn a_missing_config_file_gives_the_defaults_and_one_warning() {
    let (fake, _dir) = rig(None);

    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();

    assert_eq!(fake.server_list_source(), None);
    assert_eq!(fake.logs().iter().filter(|line| line.starts_with("warn config file not read")).count(), 1);
    fake.disable::<ServersMod>();
}

#[test]
fn url_mode_gives_the_loader_the_loopback_base() {
    let closed = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
    let text = format!("source = {{ mode = \"url\", url = \"http://127.0.0.1:{closed}/list.json\" }}\n");
    let text = text.as_str();
    let (fake, _dir) = rig(Some(text));

    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();

    assert!(fake.server_list_source().unwrap().starts_with("http://127.0.0.1:"));
    fake.disable::<ServersMod>();
}

#[test]
fn a_settings_change_replaces_the_catalog() {
    let (fake, _dir) = rig(Some(ONE_SERVER));
    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();
    let base = fake.server_list_source().unwrap();
    tick(&fake);
    FakeTable::set_config(OTHER_SERVER);

    FakeTable::push_event(ModEvent::SettingsChanged { paths: 1 });
    tick(&fake);
    tick(&fake);

    let layout = get(&base, "/api/v1.0/layout/ServerTab");
    assert!(layout.contains("Bravo") && !layout.contains("Alpha"));
    fake.disable::<ServersMod>();
}

#[test]
fn disable_withdraws_the_source() {
    let (fake, _dir) = rig(Some(ONE_SERVER));
    fake.load::<ServersMod>().unwrap();
    fake.enable::<ServersMod>().unwrap();
    assert!(fake.server_list_source().is_some());

    fake.disable::<ServersMod>();

    assert_eq!(fake.server_list_source(), None);
}

#[test]
fn the_descriptor_passes_the_manager_checker_and_a_panel_document_arrives_in_every_field() {
    let descriptor = DescriptorChecker::new(128, 256).parse(ServersMod::DESCRIPTOR).unwrap();
    let panel = r#"
source {
  mode = "url"
  url  = "https://lists.example.com/base"
}
servers = [
  { name = "Alpha", host = "alpha.example", port = 25565, motd = "line", description = "text", background = "bg.png", logo = "logo.jpg", card = "card.png" },
  { name = "Bravo", host = "bravo.example", port = 19133, motd = "", description = "", background = "", logo = "", card = "" },
]
banner = 2
"#;
    let checked = SchemaChecker::check(&descriptor.settings, HclDocument::new(panel).unwrap());

    let config = ServersConfig::parse(&checked.document.text()).unwrap();

    assert_eq!(descriptor.id(), "@alaydriem/servers");
    assert_eq!(config.source.mode, SourceMode::Url);
    assert_eq!(config.source.url, "https://lists.example.com/base");
    assert_eq!(
        config.servers[0],
        ServerRecord {
            name: "Alpha".into(),
            host: "alpha.example".into(),
            port: 25565,
            motd: "line".into(),
            description: "text".into(),
            background: Some("bg.png".into()),
            logo: Some("logo.jpg".into()),
            card: Some("card.png".into()),
            details_url: None,
        }
    );
    assert_eq!((config.servers.len(), config.servers[1].port, config.servers[1].logo.clone()), (2, 19133, None));
}

#[test]
fn the_descriptor_defaults_read_as_the_default_config() {
    let descriptor = DescriptorChecker::new(128, 256).parse(ServersMod::DESCRIPTOR).unwrap();
    let checked = SchemaChecker::check(&descriptor.settings, HclDocument::empty());

    assert_eq!(ServersConfig::parse(&checked.document.text()).unwrap(), ServersConfig::default());
}

#[test]
fn the_descriptor_parses_with_the_mod_manager_checker() {
    let descriptor = DescriptorChecker::new(128, 256).parse(ServersMod::DESCRIPTOR).unwrap();
    let field = |path: &str| {
        descriptor.settings.iter().flat_map(|section| section.fields.iter()).find(|field| field.path == path).unwrap()
    };
    let titles: Vec<&str> = descriptor.settings.iter().map(|section| section.title.as_str()).collect();
    assert_eq!(titles, ["SOURCE", "MY SERVERS"]);

    let mode = field("source.mode");
    assert_eq!(mode.label, "Server list");
    assert_eq!(mode.help, "Replaces the servers on the Play screen");
    let FieldKind::Enum { options, style } = &mode.kind else { panic!("source.mode is not an enum") };
    assert_eq!(*style, EnumStyle::Segmented);
    let labels: Vec<(&hcl::Value, &str)> = options.iter().map(|o| (&o.value, o.label.as_str())).collect();
    assert_eq!(labels, [(&hcl::Value::from("list"), "My servers"), (&hcl::Value::from("url"), "From a URL")]);

    let url = field("source.url");
    assert_eq!(url.label, "Server list URL");
    assert_eq!(url.help, "A server list file: a JSON array of server details");
    assert!(!url.help.contains("sign-in token"));
    assert_eq!(url.show_when, Some(ShowWhen { field: "source.mode".into(), equals: hcl::Value::from("url") }));

    let servers = field("servers");
    assert_eq!(servers.help, "The first server is the banner. Drag a server to the top to change it.");
    assert_eq!(servers.show_when, Some(ShowWhen { field: "source.mode".into(), equals: hcl::Value::from("list") }));
    let FieldKind::List { add, item, summary } = &servers.kind else { panic!("servers is not a list") };
    assert_eq!(add, "Add server");
    let summary = summary.as_ref().unwrap();
    assert_eq!(
        (summary.title.as_str(), summary.detail.as_deref(), summary.picture.as_deref()),
        ("name", Some("{host}:{port}"), Some("card"))
    );
    let names: Vec<&str> = item.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["name", "host", "port", "motd", "description", "background", "logo", "card", "details"]);
    let rows: Vec<Option<&str>> = item.iter().map(|i| i.row.as_deref()).collect();
    assert_eq!(&rows[..3], [Some("address"), Some("address"), Some("address")]);
    assert!(rows[3..].iter().all(Option::is_none));
    let motd = &item[3];
    assert_eq!(
        (motd.label.as_str(), motd.hint.as_deref()),
        ("Tagline", Some("Shown under the name. Empty uses the server's own name"))
    );
    let FieldKind::Text { lines, .. } = &item[4].kind else { panic!("description is not text") };
    assert_eq!((*lines, item[4].hint.as_deref()), (3, Some("Shown on the banner")));
    let hints: Vec<Option<&str>> = item[5..8].iter().map(|i| i.hint.as_deref()).collect();
    assert_eq!(hints, [Some("1920 × 1080"), Some("480 × 270 · transparent"), Some("480 × 270")]);
    let details = &item[8];
    let FieldKind::Text { format, .. } = &details.kind else { panic!("details is not text") };
    assert_eq!(
        (details.label.as_str(), details.hint.as_deref(), *format),
        ("Details URL", Some("A server details JSON file"), Some(TextFormat::Url))
    );

    assert!(descriptor.settings.iter().flat_map(|section| section.fields.iter()).all(|field| field.path != "banner"));
}

#[test]
fn a_config_without_main_menu_turns_it_on() {
    let config = ServersConfig::parse("source = { mode = \"list\", url = \"\" }\n").unwrap();
    assert!(config.main_menu);
    let off = ServersConfig::parse("main_menu = false\n").unwrap();
    assert!(!off.main_menu);
}
