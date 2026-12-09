use servers_core::{DetailsError, DetailsFile};

const EXAMPLE: &str = r#"{
  "format": 1,
  "host": "play.example.net",
  "port": 19132,
  "name": "Tbs8 Survival",
  "tagline": "DECEMBER EVENT | SURVIVAL",
  "description": "Long text for the detail page.",
  "creator": "Tbs8 Team",
  "images": {
    "banner": "https://example.net/banner.png",
    "background": "https://example.net/background.png",
    "logo": "https://example.net/logo.png",
    "creator": "https://example.net/creator.png",
    "card": "https://example.net/card.png"
  },
  "news": { "title": "Season 3", "description": "New map, reset economy." },
  "activities": [
    { "title": "Skyblock", "subtitle": "Start on one island", "description": "Grow your island.", "image": "https://example.net/skyblock.png" }
  ]
}"#;

#[test]
fn one_object_gives_one_server() {
    let file = DetailsFile::parse(EXAMPLE).unwrap();
    assert_eq!(file.refused, 0);
    assert_eq!(file.servers.len(), 1);
    let server = &file.servers[0];
    assert_eq!(server.host.as_deref(), Some("play.example.net"));
    assert_eq!(server.port, 19132);
    assert_eq!(server.name.as_deref(), Some("Tbs8 Survival"));
    assert_eq!(server.tagline.as_deref(), Some("DECEMBER EVENT | SURVIVAL"));
    assert_eq!(server.creator.as_deref(), Some("Tbs8 Team"));
    assert_eq!(server.images.banner.as_deref(), Some("https://example.net/banner.png"));
    assert_eq!(server.images.card.as_deref(), Some("https://example.net/card.png"));
    assert_eq!(server.news.as_ref().unwrap().title, "Season 3");
    assert_eq!(server.activities.len(), 1);
    assert_eq!(server.activities[0].subtitle, "Start on one island");
    assert_eq!(server.activities[0].image.as_deref(), Some("https://example.net/skyblock.png"));
}

#[test]
fn an_array_gives_its_servers_in_order() {
    let text = r#"[
        {"format":1,"host":"a.example","name":"First"},
        {"format":1,"host":"b.example","name":"Second"}
    ]"#;
    let file = DetailsFile::parse(text).unwrap();
    assert_eq!(file.refused, 0);
    let names: Vec<_> = file.servers.iter().map(|s| s.name.as_deref()).collect();
    assert_eq!(names, vec![Some("First"), Some("Second")]);
}

#[test]
fn a_list_keeps_good_items_and_counts_refused_ones() {
    let text = r#"[
        {"format":1,"host":"a.example","name":"Good"},
        {"format":2,"host":"b.example","name":"Future"},
        {"host":"c.example","name":"No format"},
        "not an object"
    ]"#;
    let file = DetailsFile::parse(text).unwrap();
    assert_eq!(file.servers.len(), 1);
    assert_eq!(file.servers[0].name.as_deref(), Some("Good"));
    assert_eq!(file.refused, 3);
}

#[test]
fn port_defaults_to_19132() {
    let file = DetailsFile::parse(r#"{"format":1,"host":"a.example"}"#).unwrap();
    assert_eq!(file.servers[0].port, 19132);

    let file = DetailsFile::parse(r#"{"format":1,"host":"a.example","port":70000}"#).unwrap();
    assert!(file.servers.is_empty());
    assert_eq!(file.refused, 1);
}

#[test]
fn limits_cut_text_and_activities() {
    let name = "n".repeat(100);
    let description = "d".repeat(2000);
    let activities: Vec<String> = (0..12).map(|i| format!(r#"{{"title":"a{i}"}}"#)).collect();
    let text = format!(
        r#"{{"format":1,"host":"a.example","name":"{name}","description":"{description}","activities":[{}]}}"#,
        activities.join(",")
    );
    let file = DetailsFile::parse(&text).unwrap();
    let server = &file.servers[0];
    assert_eq!(server.name.as_ref().unwrap().chars().count(), 64);
    assert_eq!(server.description.as_ref().unwrap().chars().count(), 1000);
    assert_eq!(server.activities.len(), 10);
    assert_eq!(server.activities[9].title, "a9");
}

#[test]
fn cuts_count_characters_not_bytes() {
    // Two-byte characters: a byte cut at 64 would split one.
    let tagline = "é".repeat(100);
    let text = format!(r#"{{"format":1,"host":"a.example","tagline":"{tagline}"}}"#);
    let file = DetailsFile::parse(&text).unwrap();
    assert_eq!(file.servers[0].tagline.as_deref(), Some("é".repeat(64).as_str()));

    // A four-byte character sits at the cut.
    let name = format!("{}😀tail", "x".repeat(63));
    let text = format!(r#"{{"format":1,"host":"a.example","name":"{name}"}}"#);
    let file = DetailsFile::parse(&text).unwrap();
    assert_eq!(file.servers[0].name.as_deref(), Some(format!("{}😀", "x".repeat(63)).as_str()));
}

#[test]
fn news_and_activity_text_is_cut() {
    let long = "t".repeat(100);
    let long_description = "d".repeat(1500);
    let text = format!(
        r#"{{"format":1,"host":"a.example","news":{{"title":"{long}","description":"{long_description}"}},
        "activities":[{{"title":"{long}","subtitle":"{long}","description":"{long_description}"}}]}}"#
    );
    let file = DetailsFile::parse(&text).unwrap();
    let server = &file.servers[0];
    let news = server.news.as_ref().unwrap();
    assert_eq!(news.title.chars().count(), 64);
    assert_eq!(news.description.chars().count(), 1000);
    let activity = &server.activities[0];
    assert_eq!(activity.title.chars().count(), 64);
    assert_eq!(activity.subtitle.chars().count(), 64);
    assert_eq!(activity.description.chars().count(), 1000);
}

#[test]
fn blank_text_counts_as_absent() {
    let text = r#"{"format":1,"host":"a.example","name":"   ","tagline":"",
        "images":{"banner":" "},"activities":[{"title":"A","image":""}]}"#;
    let file = DetailsFile::parse(text).unwrap();
    let server = &file.servers[0];
    assert_eq!(server.name, None);
    assert_eq!(server.tagline, None);
    assert_eq!(server.images.banner, None);
    assert_eq!(server.activities[0].image, None);
}

#[test]
fn unknown_fields_are_ignored() {
    let text = r#"{"format":1,"host":"a.example","name":"X",
        "links":{"discord":"https://example.net"},
        "images":{"banner":"https://example.net/b.png","hero":"https://example.net/h.png"},
        "news":{"title":"N","description":"D","date":"today"},
        "activities":[{"title":"A","subtitle":"S","description":"D","rating":5}]}"#;
    let file = DetailsFile::parse(text).unwrap();
    assert_eq!(file.refused, 0);
    assert_eq!(file.servers[0].activities[0].title, "A");
}

#[test]
fn bad_files_are_errors() {
    let big = " ".repeat(256 * 1024 + 1);
    assert_eq!(DetailsFile::parse(&big).unwrap_err(), DetailsError::TooLarge);
    assert_eq!(DetailsFile::parse("not json").unwrap_err(), DetailsError::NotJson);
    assert_eq!(DetailsFile::parse("42").unwrap_err(), DetailsError::NotDetails);
}

#[test]
fn a_file_of_exactly_256_kb_is_read() {
    let mut text = String::from(r#"{"format":1,"host":"a.example"}"#);
    text.push_str(&" ".repeat(256 * 1024 - text.len()));
    assert_eq!(text.len(), 256 * 1024);
    let file = DetailsFile::parse(&text).unwrap();
    assert_eq!(file.servers.len(), 1);
}
