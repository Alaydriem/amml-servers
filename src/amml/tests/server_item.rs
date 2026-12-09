use alaydriem_servers::ServersConfig;

#[test]
fn a_details_url_is_read_into_the_record() {
    let text = r#"
servers = [
  { name = "A", host = "a.example", port = 19132, details = "https://x/y.json" },
  { name = "B", host = "b.example", port = 19132, details = "" },
  { name = "C", host = "c.example", port = 19132 },
]
"#;

    let config = ServersConfig::parse(text).unwrap();

    let details: Vec<Option<&str>> = config.servers.iter().map(|s| s.details_url.as_deref()).collect();
    assert_eq!(details, [Some("https://x/y.json"), None, None]);
}
