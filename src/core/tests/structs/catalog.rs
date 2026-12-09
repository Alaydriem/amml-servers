use std::sync::Arc;

use servers_core::{
    Catalog, CatalogEntry, DetailImages, DetailsBook, DetailsFile, ImageKind, ImageSource, ServerDetails, ServerRecord,
    ServerStatus,
};

fn entry(record: ServerRecord, details: Option<ServerDetails>, status: Option<&str>) -> CatalogEntry {
    CatalogEntry {
        id: Catalog::slot_id(0),
        record,
        status: status.map(|name| ServerStatus { name: name.into(), version: "1".into(), players: 1, max_players: 2 }),
        details: details.map(Arc::new),
    }
}

fn record() -> ServerRecord {
    ServerRecord { host: "h.example".into(), port: 19132, ..ServerRecord::default() }
}

#[test]
fn typed_values_win_over_details() {
    let details = ServerDetails {
        name: Some("Theirs".into()),
        tagline: Some("Their tagline".into()),
        description: Some("Their description".into()),
        creator: Some("Their creator".into()),
        ..ServerDetails::default()
    };
    let typed = ServerRecord {
        name: "Mine".into(),
        motd: "My tagline".into(),
        description: "My description".into(),
        ..record()
    };
    let e = entry(typed, Some(details.clone()), Some("Status"));
    assert_eq!(e.name(), "Mine");
    assert_eq!(e.tagline(), "My tagline");
    assert_eq!(e.description(), "My description");
    assert_eq!(e.creator(), Some("Their creator"));

    let e = entry(record(), Some(details), Some("Status"));
    assert_eq!(e.name(), "Theirs");
    assert_eq!(e.tagline(), "Their tagline");
    assert_eq!(e.description(), "Their description");
}

#[test]
fn fallbacks_follow_the_mapping_table() {
    let e = entry(record(), None, Some("Status name"));
    assert_eq!(e.name(), "Status name");
    assert_eq!(e.tagline(), "Status name");
    assert_eq!(e.description(), "");
    assert_eq!(e.creator(), None);
    assert!(e.news().is_none());
    assert!(e.activities().is_empty());

    let e = entry(record(), Some(ServerDetails::default()), None);
    assert_eq!(e.name(), "");
    assert_eq!(e.tagline(), "");
    assert_eq!(e.image(ImageKind::Logo), None);
    assert_eq!(e.image(ImageKind::Background), None);
}

#[test]
fn blank_typed_values_fall_through() {
    let typed = ServerRecord { name: "  ".into(), motd: " ".into(), description: " ".into(), ..record() };
    let details = ServerDetails { name: Some("Theirs".into()), ..ServerDetails::default() };
    let e = entry(typed, Some(details), Some("Status"));
    assert_eq!(e.name(), "Theirs");
    assert_eq!(e.tagline(), "Status");
    assert_eq!(e.description(), "");
}

#[test]
fn images_fall_back_as_the_spec_says() {
    let typed = ServerRecord { background: Some("bg.png".into()), ..record() };
    let e = entry(typed, None, None);
    assert_eq!(e.image(ImageKind::Banner), Some(ImageSource::Player("bg.png".into())));
    assert_eq!(e.image(ImageKind::Card), Some(ImageSource::Player("bg.png".into())));
    assert_eq!(e.image(ImageKind::Background), Some(ImageSource::Player("bg.png".into())));
    assert_eq!(e.image(ImageKind::Logo), None);

    let details = ServerDetails {
        images: DetailImages { logo: Some("https://x/logo.png".into()), ..DetailImages::default() },
        ..ServerDetails::default()
    };
    let e = entry(record(), Some(details.clone()), None);
    assert_eq!(e.image(ImageKind::Creator), Some(ImageSource::Fetched("https://x/logo.png".into())));
    assert_eq!(e.image(ImageKind::Banner), None);

    let typed = ServerRecord { logo: Some("mine.png".into()), ..record() };
    let e = entry(typed, Some(details), None);
    assert_eq!(e.image(ImageKind::Logo), Some(ImageSource::Player("mine.png".into())));
    assert_eq!(e.image(ImageKind::Creator), Some(ImageSource::Player("mine.png".into())));
}

#[test]
fn each_image_kind_reads_its_own_details_field() {
    let details = ServerDetails {
        images: DetailImages {
            banner: Some("b".into()),
            background: Some("g".into()),
            logo: Some("l".into()),
            creator: Some("c".into()),
            card: Some("k".into()),
        },
        ..ServerDetails::default()
    };
    let typed = ServerRecord { card: Some("typed-card.png".into()), ..record() };
    let e = entry(typed, Some(details), None);
    let fetched = |name: &str| Some(ImageSource::Fetched(name.into()));
    assert_eq!(e.image(ImageKind::Banner), fetched("b"));
    assert_eq!(e.image(ImageKind::Background), fetched("g"));
    assert_eq!(e.image(ImageKind::Logo), fetched("l"));
    assert_eq!(e.image(ImageKind::Creator), fetched("c"));
    assert_eq!(e.image(ImageKind::Card), Some(ImageSource::Player("typed-card.png".into())));
}

fn list(count: usize, duplicate_of_first_at: usize) -> DetailsFile {
    let mut servers: Vec<ServerDetails> = (0..count)
        .map(|i| ServerDetails {
            host: Some(format!("h{i}.example")),
            port: 19132,
            name: Some(format!("S{i}")),
            ..ServerDetails::default()
        })
        .collect();
    servers[duplicate_of_first_at].host = Some("H0.EXAMPLE".into());
    DetailsFile { servers, refused: 0 }
}

#[test]
fn from_list_keeps_order_slots_and_the_first_duplicate() {
    let file = list(18, 5);
    let catalog = Catalog::from_list(&file, "http://127.0.0.1:1/".into());
    assert_eq!(catalog.entries().len(), 16);
    assert_eq!(catalog.dropped(), 1);
    let first = &catalog.entries()[0];
    assert_eq!(first.id, Catalog::slot_id(0));
    assert_eq!(first.record.host, "h0.example");
    assert_eq!(first.record.port, 19132);
    assert_eq!(first.name(), "S0");
    assert_eq!(first.details.as_ref().and_then(|d| d.name.as_deref()), Some("S0"));
    assert_eq!(catalog.entries()[5].name(), "S6");
}

#[test]
fn from_list_skips_servers_without_a_host() {
    let file = DetailsFile {
        servers: vec![
            ServerDetails { host: None, port: 19132, ..ServerDetails::default() },
            ServerDetails { host: Some("a.example".into()), port: 19132, ..ServerDetails::default() },
        ],
        refused: 0,
    };
    let catalog = Catalog::from_list(&file, "http://b".into());
    assert_eq!(catalog.entries().len(), 1);
    assert_eq!(catalog.entries()[0].record.host, "a.example");
}

#[test]
fn with_details_reads_each_records_url() {
    let records = vec![
        ServerRecord {
            name: "A".into(),
            host: "a".into(),
            port: 1,
            details_url: Some("u1".into()),
            ..ServerRecord::default()
        },
        ServerRecord {
            name: "B".into(),
            host: "b".into(),
            port: 2,
            details_url: Some("u2".into()),
            ..ServerRecord::default()
        },
        ServerRecord {
            name: "C".into(),
            host: "c".into(),
            port: 3,
            details_url: Some("unknown".into()),
            ..ServerRecord::default()
        },
        ServerRecord { name: "D".into(), host: "d".into(), port: 4, ..ServerRecord::default() },
    ];
    let book = DetailsBook::new();
    for (url, name) in [("u1", "One"), ("u2", "Two")] {
        let server = ServerDetails { name: Some(name.into()), ..ServerDetails::default() };
        book.record(url, Arc::new(DetailsFile { servers: vec![server], refused: 0 }));
    }
    let catalog = Catalog::new(records, "http://b".into()).with_details(&book);
    let names: Vec<_> = catalog.entries().iter().map(|e| e.details.as_ref().and_then(|d| d.name.clone())).collect();
    assert_eq!(names, vec![Some("One".into()), Some("Two".into()), None, None]);
}

#[test]
fn image_url_names_the_folder_of_each_source() {
    let catalog = Catalog::new(Vec::new(), "http://127.0.0.1:5000/".into());
    assert_eq!(catalog.image_url(&ImageSource::Player("a.png".into())), "http://127.0.0.1:5000/img/a.png");
    assert_eq!(catalog.image_url(&ImageSource::Fetched("b.png".into())), "http://127.0.0.1:5000/fetched/b.png");
}
