// Helpers outside #[test] functions unwrap; a failure there is a test failure.
#![allow(clippy::unwrap_used)]

use servers_core::{AnswerBuilder, Catalog, DetailsFile, ServerRecord, ServerStatus, StatusBook};

fn record(name: &str, host: &str, port: u16) -> ServerRecord {
    ServerRecord {
        name: name.into(),
        host: host.into(),
        port,
        motd: format!("{name} motd"),
        description: format!("{name} description"),
        background: Some("bg.png".into()),
        logo: Some("logo.png".into()),
        card: Some("card.png".into()),
        details_url: None,
    }
}

fn catalog(records: Vec<ServerRecord>) -> Catalog {
    Catalog::new(records, "http://127.0.0.1:5000/".into())
}

#[test]
fn blob_lists_each_record_with_every_protocol_key() {
    let c = catalog(vec![record("One", "Play.Example.net", 19132)]);
    let blob = AnswerBuilder::new(&c).blob();
    assert_eq!(blob["status"], "OK");
    assert_eq!(blob["code"], 200);
    assert_eq!(blob["data"]["Count"], 16);
    assert_eq!(blob["data"]["ConfigurationName"], "DEFAULT");
    let item = &blob["data"]["Items"][0];
    for key in [
        "Id",
        "Type",
        "AlternateIds",
        "Title",
        "Description",
        "ContentType",
        "Platforms",
        "Tags",
        "CreationDate",
        "LastModifiedDate",
        "StartDate",
        "Contents",
        "Images",
        "ItemReferences",
        "DisplayProperties",
        "IsStackable",
        "CreatorEntityKey",
        "IsHydrated",
        "Keywords",
    ] {
        assert!(item.get(key).is_some(), "missing {key}");
    }
    for key in [
        "experienceId",
        "creatorName",
        "url",
        "port",
        "minClientVersion",
        "maxClientVersion",
        "requireXBL",
        "availableGames",
        "news",
        "newsTitle",
        "originalCreatorId",
        "storePageId",
        "whitelistUrl",
        "allowListUrl",
        "requiredExperiments",
    ] {
        assert!(item["DisplayProperties"].get(key).is_some(), "missing {key}");
    }
    let id = Catalog::slot_id(0);
    assert_eq!(item["Id"], id.as_str());
    assert_eq!(item["DisplayProperties"]["experienceId"], id.as_str());
    assert_eq!(item["DisplayProperties"]["url"], "Play.Example.net");
    assert_eq!(item["DisplayProperties"]["port"], 19132);
    assert_eq!(item["Title"]["NEUTRAL"], "One");
    let images = item["Images"].as_array().unwrap();
    let tags: Vec<_> = images.iter().map(|i| i["Tag"].as_str().unwrap()).collect();
    assert_eq!(tags, ["Thumbnail", "Icon", "Banner"]);
    assert_eq!(images[0]["Url"], "http://127.0.0.1:5000/img/card.png");
    assert_eq!(images[1]["Url"], "http://127.0.0.1:5000/img/logo.png");
    assert_eq!(images[2]["Url"], "http://127.0.0.1:5000/img/bg.png");
}

#[test]
fn layout_has_the_banner_then_my_servers() {
    let c = Catalog::new(vec![record("One", "a.net", 1), record("Two", "b.net", 2)], "http://x".into());
    let layout = AnswerBuilder::new(&c).layout();
    let structure = &layout["result"]["layoutStructure"];
    assert_eq!(structure["refreshPolicy"]["timeToLiveInSeconds"], 5);
    assert_eq!(structure["refreshPolicy"]["minRefreshDelayInSeconds"], 5);
    let fabs = structure["body"]["fabs"].as_array().unwrap();
    assert_eq!(fabs.len(), 2);
    assert_eq!(fabs[0]["$type"], "ExperienceFab");
    assert_eq!(fabs[0]["variant"], "feature-play");
    assert_eq!(fabs[0]["refreshPolicy"]["timeToLiveInSeconds"], 5);
    let exp = &fabs[0]["experience"];
    assert_eq!(exp["experienceId"], Catalog::slot_id(0).as_str());
    assert_eq!(exp["title"]["value"], "One");
    assert_eq!(exp["mode"], "Public");
    assert_eq!(exp["creatorName"], "Servers");
    assert_eq!(exp["description"]["value"], "One description");
    assert_eq!(exp["listing"]["motd"]["value"], "One motd");
    assert_eq!(exp["activities"].as_array().unwrap().len(), 0);
    assert_eq!(exp["backgroundImage"]["half"]["url"], "http://x/img/bg.png");
    assert_eq!(exp["logoImage"]["quarter"]["url"], "http://x/img/logo.png");
    assert_eq!(exp["listing"]["displayImage"]["full"]["url"], "http://x/img/card.png");
    assert_eq!(fabs[1]["$type"], "ExperienceListFab");
    assert_eq!(fabs[1]["variant"], "grid");
    assert_eq!(fabs[1]["id"], "PortalsAllServersStaticPreFab");
    assert_eq!(fabs[1]["title"]["value"], "My servers");
    assert_eq!(fabs[1]["refreshPolicy"]["timeToLiveInSeconds"], 5);
    assert_eq!(fabs[1]["refreshPolicy"]["minRefreshDelayInSeconds"], 5);
    let list = fabs[1]["pagedExperiences"]["experiences"].as_array().unwrap();
    assert_eq!(list.len(), 2);
}

#[test]
fn refresh_policy_ttl_is_5_seconds() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    let layout = builder.layout();
    let structure = &layout["result"]["layoutStructure"];
    assert_eq!(structure["refreshPolicy"]["timeToLiveInSeconds"], 5);
    let fabs = structure["body"]["fabs"].as_array().unwrap();
    assert_eq!(fabs[0]["refreshPolicy"]["timeToLiveInSeconds"], 5);
    assert_eq!(fabs[1]["refreshPolicy"]["timeToLiveInSeconds"], 5);
    let answered = builder.fabs(&[]);
    for fab in answered["result"]["fabs"].as_array().unwrap() {
        assert_eq!(fab["refreshPolicy"]["timeToLiveInSeconds"], 5);
    }
}

#[test]
fn the_first_entry_is_the_banner() {
    let c = catalog(vec![record("First", "a.net", 1), record("Second", "b.net", 2)]);
    assert_eq!(c.banner().unwrap().record.name, "First");
    assert!(catalog(vec![]).banner().is_none());
}

#[test]
fn the_banner_and_every_card_link_to_their_detail_page() {
    let c = catalog(vec![record("One", "a.net", 1), record("Two", "b.net", 2)]);
    let builder = AnswerBuilder::new(&c);
    let layout = builder.layout();
    let fabs = &layout["result"]["layoutStructure"]["body"]["fabs"];
    let one = Catalog::slot_id(0);
    let two = Catalog::slot_id(1);
    let banner_link = &fabs[0]["experience"]["linksTo"];
    assert_eq!(banner_link["type"], "layout");
    assert_eq!(banner_link["id"], AnswerBuilder::detail_page_id(&one).as_str());
    let cards = fabs[1]["pagedExperiences"]["experiences"].as_array().unwrap();
    assert_eq!(cards[0]["linksTo"]["id"], AnswerBuilder::detail_page_id(&one).as_str());
    assert_eq!(cards[1]["linksTo"]["id"], AnswerBuilder::detail_page_id(&two).as_str());
    assert_eq!(cards[1]["linksTo"]["type"], "layout");
    assert!(AnswerBuilder::detail_page_id(&one).starts_with(&format!("mcd_experiencepdp_{one}_")));
}

#[test]
fn the_detail_page_shows_the_server_and_none_for_an_unknown_id() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    let id = Catalog::slot_id(0);
    let page = builder.detail_page(&id).unwrap();
    let layout = &page["result"]["layoutStructure"];
    assert_eq!(layout["id"], AnswerBuilder::detail_page_id(&id).as_str());
    assert_eq!(layout["refreshPolicy"]["timeToLiveInSeconds"], 5);
    let fab = &layout["body"]["fabs"][0];
    assert_eq!(fab["$type"], "ExperiencePdpFab");
    assert_eq!(fab["id"], AnswerBuilder::detail_page_id(&id).as_str());
    let pdp = &fab["experiencePdp"];
    assert_eq!(pdp["experienceId"], id.as_str());
    assert_eq!(pdp["title"]["value"], "One");
    assert_eq!(pdp["description"]["value"], "One description");
    assert_eq!(pdp["creatorName"], "Servers");
    assert_eq!(pdp["motds"][0]["value"], "One motd");
    assert_eq!(pdp["backgroundImage"]["full"]["url"], "http://127.0.0.1:5000/img/bg.png");
    assert_eq!(pdp["logoImage"]["full"]["url"], "http://127.0.0.1:5000/img/logo.png");
    assert_eq!(pdp["banner"]["full"]["url"], "http://127.0.0.1:5000/img/bg.png");
    assert!(pdp["activities"].as_array().unwrap().is_empty());
    assert!(builder.detail_page("nope").is_none());
}

#[test]
fn join_answers_nethernet_for_a_known_id_and_none_otherwise() {
    let c = catalog(vec![record("One", "Play.Example.net", 19133)]);
    let builder = AnswerBuilder::new(&c);
    let id = Catalog::slot_id(0);
    let join = builder.join(&id).unwrap();
    assert_eq!(join["result"]["networkProtocol"], "NetherNet");
    assert_eq!(join["result"]["ipV4Address"], "Play.Example.net");
    assert_eq!(join["result"]["port"], 19133);
    assert_eq!(join["result"]["destinationInfo"]["experienceId"], id.as_str());
    assert_eq!(join["result"]["destinationInfo"]["experienceName"], "One");
    assert!(builder.join("nope").is_none());
    assert_eq!(builder.player_counts()["result"].as_array().unwrap().len(), 0);
}

#[test]
fn records_without_host_or_port_are_left_out() {
    let c = catalog(vec![record("NoHost", "", 1), record("NoPort", "a.net", 0), record("Ok", "b.net", 2)]);
    let builder = AnswerBuilder::new(&c);
    assert_eq!(builder.blob()["data"]["Items"][0]["Title"]["NEUTRAL"], "Ok");
    let layout = builder.layout();
    let list = &layout["result"]["layoutStructure"]["body"]["fabs"][1]["pagedExperiences"]["experiences"];
    assert_eq!(list.as_array().unwrap().len(), 1);

    let empty = catalog(vec![]);
    let layout = AnswerBuilder::new(&empty).layout();
    let fabs = layout["result"]["layoutStructure"]["body"]["fabs"].as_array().unwrap();
    assert_eq!(fabs.len(), 1);
    assert_eq!(fabs[0]["id"], "PortalsAllServersStaticPreFab");
}

#[test]
fn a_slot_keeps_its_id_whatever_server_is_in_it_and_duplicates_collapse() {
    let a = catalog(vec![record("Old", "a.net", 1)]);
    let b = catalog(vec![record("New", "other.net", 7)]);
    assert_eq!(a.entries()[0].id, b.entries()[0].id);
    assert_eq!(a.entries()[0].id, Catalog::slot_id(0));
    let c = catalog(vec![record("First", "a.net", 1), record("Second", "A.NET", 1), record("Third", "b.net", 1)]);
    assert_eq!(c.entries().len(), 2);
    assert_eq!(c.entries()[0].record.name, "First");
    assert_eq!(c.entries()[1].id, Catalog::slot_id(1));
}

#[test]
fn the_blob_lists_every_slot_and_an_empty_slot_has_no_address() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let blob = AnswerBuilder::new(&c).blob();
    let items = blob["data"]["Items"].as_array().unwrap();
    assert_eq!(items.len(), Catalog::SLOTS);
    for (index, item) in items.iter().enumerate() {
        assert_eq!(item["Id"], Catalog::slot_id(index).as_str());
        assert_eq!(item["DisplayProperties"]["experienceId"], Catalog::slot_id(index).as_str());
    }
    assert_eq!(items[0]["DisplayProperties"]["url"], "a.net");
    assert_eq!(items[1]["DisplayProperties"]["url"], "");
    assert_eq!(items[1]["Title"]["NEUTRAL"], "");
    assert!(items[1]["Images"].as_array().unwrap().is_empty());
    let empty = catalog(vec![]);
    assert_eq!(AnswerBuilder::new(&empty).blob()["data"]["Count"], 16);
}

#[test]
fn servers_past_the_last_slot_are_left_out_and_counted() {
    let records: Vec<ServerRecord> = (1..=18).map(|n| record(&format!("S{n}"), "a.net", n)).collect();
    let c = catalog(records);
    assert_eq!(c.entries().len(), Catalog::SLOTS);
    assert_eq!(c.dropped(), 2);
    assert_eq!(c.entries()[15].record.name, "S16");
    assert_eq!(catalog(vec![record("One", "a.net", 1)]).dropped(), 0);
}

#[test]
fn a_join_for_a_slot_answers_the_server_in_it_now() {
    let before = catalog(vec![record("Old", "old.net", 1)]);
    let after = catalog(vec![record("New", "new.net", 2), record("Old", "old.net", 1)]);
    let id = Catalog::slot_id(0);
    assert_eq!(AnswerBuilder::new(&before).join(&id).unwrap()["result"]["ipV4Address"], "old.net");
    let join = AnswerBuilder::new(&after).join(&id).unwrap();
    assert_eq!(join["result"]["ipV4Address"], "new.net");
    assert_eq!(join["result"]["port"], 2);
    assert_eq!(join["result"]["destinationInfo"]["experienceName"], "New");
}

#[test]
fn an_empty_tagline_shows_the_name_the_server_gives_itself() {
    let mut bare = record("Bare", "a.net", 1);
    bare.motd = "  ".into();
    let book = StatusBook::new();
    let status = ServerStatus { name: "Truly Bedrock".into(), version: "1.26.70".into(), players: 2, max_players: 50 };
    book.record("A.NET", 1, status.clone());
    book.record("b.net", 2, status);
    let c = catalog(vec![bare, record("Own", "b.net", 2), record("Unknown", "c.net", 3)]).with_statuses(&book);
    let builder = AnswerBuilder::new(&c);
    let layout = builder.layout();
    let fabs = &layout["result"]["layoutStructure"]["body"]["fabs"];
    let cards = fabs[1]["pagedExperiences"]["experiences"].as_array().unwrap();
    assert_eq!(cards[0]["listing"]["motd"]["value"], "Truly Bedrock · 2 / 50 online");
    assert_eq!(cards[1]["listing"]["motd"]["value"], "Own motd · 2 / 50 online");
    assert_eq!(cards[2]["listing"]["motd"]["value"], "Unknown motd");
    assert_eq!(fabs[0]["experience"]["listing"]["motd"]["value"], "Truly Bedrock · 2 / 50 online");
    let page = builder.detail_page(&Catalog::slot_id(0)).unwrap();
    assert_eq!(
        page["result"]["layoutStructure"]["body"]["fabs"][0]["experiencePdp"]["motds"][0]["value"],
        "Truly Bedrock"
    );
    let motds = &page["result"]["layoutStructure"]["body"]["fabs"][0]["experiencePdp"]["motds"];
    assert_eq!(motds[1]["value"], "2 / 50 online");
    let counts = builder.player_counts();
    let counts = counts["result"].as_array().unwrap();
    assert_eq!(counts.len(), 2);
    assert_eq!(counts[0]["experienceId"], Catalog::slot_id(0).as_str());
    assert_eq!(counts[0]["playerCount"], 2);
    let no_status = catalog(vec![record("Unknown", "c.net", 3)]);
    assert_eq!(no_status.entries()[0].tagline(), "Unknown motd");
    let mut silent = record("Silent", "a.net", 1);
    silent.motd = String::new();
    let only_counts = catalog(vec![silent]).with_statuses(&book);
    assert_eq!(only_counts.entries()[0].card_line(), "Truly Bedrock · 2 / 50 online");
}

#[test]
fn a_record_without_images_has_no_image_urls() {
    let mut r = record("Bare", "a.net", 1);
    r.background = None;
    r.logo = None;
    r.card = None;
    let c = catalog(vec![r]);
    let builder = AnswerBuilder::new(&c);
    assert!(builder.blob()["data"]["Items"][0]["Images"].as_array().unwrap().is_empty());
    let layout = builder.layout();
    let fabs = &layout["result"]["layoutStructure"]["body"]["fabs"];
    let exp = &fabs[0]["experience"];
    assert!(exp.get("backgroundImage").is_none());
    assert!(exp.get("logoImage").is_none());
    assert!(exp["listing"].get("displayImage").is_none());
    let listed = &fabs[1]["pagedExperiences"]["experiences"][0];
    assert!(listed["listing"].get("displayImage").is_none());
    assert!(!layout.to_string().contains("/img/"));
}

#[test]
fn fabs_without_known_ids_gives_all_fabs() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    assert_eq!(builder.fabs(&[])["result"]["fabs"].as_array().unwrap().len(), 2);
    assert_eq!(builder.fabs(&["other"])["result"]["fabs"].as_array().unwrap().len(), 2);
    let one = builder.fabs(&["PortalsAllServersStaticPreFab", "other"]);
    let fabs = one["result"]["fabs"].as_array().unwrap();
    assert_eq!(fabs.len(), 1);
    assert_eq!(fabs[0]["id"], "PortalsAllServersStaticPreFab");
}

#[test]
fn fabs_for_a_detail_page_id_gives_that_detail_page_fab() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    let id = Catalog::slot_id(0);
    let page = AnswerBuilder::detail_page_id(&id);
    let answer = builder.fabs(&[page.as_str()]);
    let fabs = answer["result"]["fabs"].as_array().unwrap();
    assert_eq!(fabs.len(), 1);
    assert_eq!(fabs[0]["$type"], "ExperiencePdpFab");
    assert_eq!(fabs[0]["id"], page.as_str());
    assert_eq!(fabs[0]["experiencePdp"]["experienceId"], id.as_str());
}

const DETAILS: &str = r#"{
    "format": 1,
    "host": "play.example.net",
    "port": 19140,
    "name": "Tbs8 Survival",
    "tagline": "DECEMBER EVENT",
    "description": "Long text.",
    "creator": "Tbs8 Team",
    "images": {"banner": "ban.png", "background": "back.png", "logo": "lg.png", "creator": "cr.png", "card": "cd.png"},
    "news": {"title": "Season 3", "description": "New map."},
    "activities": [
        {"title": "Skyblock", "subtitle": "One island", "description": "Grow it.", "image": "sky.png"},
        {"title": "Bare", "subtitle": "No image", "description": "Nothing."}
    ]
}"#;

fn detailed() -> Catalog {
    let file = DetailsFile::parse(DETAILS).unwrap();
    Catalog::from_list(&file, "http://x".into())
}

fn image_set(url: &str) -> serde_json::Value {
    serde_json::json!({"full": {"url": url}, "half": {"url": url}, "quarter": {"url": url}})
}

fn pdp(builder: &AnswerBuilder, id: &str) -> serde_json::Value {
    builder.detail_page(id).unwrap()["result"]["layoutStructure"]["body"]["fabs"][0]["experiencePdp"].clone()
}

#[test]
fn the_detail_page_has_every_field_of_the_details() {
    let c = detailed();
    let builder = AnswerBuilder::new(&c);
    let page = pdp(&builder, &Catalog::slot_id(0));
    let mut keys: Vec<&str> = page.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "activities",
            "backgroundImage",
            "banner",
            "creatorImage",
            "creatorName",
            "description",
            "experienceId",
            "logoImage",
            "motds",
            "news",
            "title"
        ]
    );
    assert_eq!(page["title"], serde_json::json!({"value": "Tbs8 Survival"}));
    assert_eq!(page["description"], serde_json::json!({"value": "Long text."}));
    assert_eq!(page["creatorName"], "Tbs8 Team");
    assert_eq!(page["motds"][0]["value"], "DECEMBER EVENT");
    assert_eq!(page["banner"], image_set("http://x/fetched/ban.png"));
    assert_eq!(page["backgroundImage"], image_set("http://x/fetched/back.png"));
    assert_eq!(page["logoImage"], image_set("http://x/fetched/lg.png"));
    assert_eq!(page["creatorImage"], image_set("http://x/fetched/cr.png"));
    assert_eq!(page["news"], serde_json::json!({"title": {"value": "Season 3"}, "description": {"value": "New map."}}));
    assert_eq!(
        page["activities"][0],
        serde_json::json!({
            "title": {"value": "Skyblock"},
            "subtitle": {"value": "One island"},
            "description": {"value": "Grow it."},
            "image": image_set("http://x/fetched/sky.png"),
        })
    );
}

#[test]
fn without_details_the_page_is_as_before() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    let page = pdp(&builder, &Catalog::slot_id(0));
    assert_eq!(page["creatorName"], "Servers");
    assert!(page["activities"].as_array().unwrap().is_empty());
    assert!(page.get("news").is_none());
    assert_eq!(page["banner"], page["backgroundImage"]);
    assert_eq!(page["banner"], image_set("http://127.0.0.1:5000/img/bg.png"));
}

#[test]
fn an_activity_without_an_image_has_no_image_key() {
    let c = detailed();
    let page = pdp(&AnswerBuilder::new(&c), &Catalog::slot_id(0));
    let bare = page["activities"][1].as_object().unwrap();
    assert!(!bare.contains_key("image"));
    assert_eq!(bare["title"]["value"], "Bare");
}

#[test]
fn the_banner_and_listing_use_resolved_values() {
    let c = detailed();
    let builder = AnswerBuilder::new(&c);
    let layout = builder.layout();
    let fabs = &layout["result"]["layoutStructure"]["body"]["fabs"];
    let experience = &fabs[0]["experience"];
    assert_eq!(fabs[0]["title"]["value"], "Tbs8 Survival");
    assert_eq!(experience["title"]["value"], "Tbs8 Survival");
    assert_eq!(experience["description"]["value"], "Long text.");
    assert_eq!(experience["creatorName"], "Tbs8 Team");
    assert_eq!(experience["listing"]["displayImage"], image_set("http://x/fetched/cd.png"));
    assert_eq!(experience["listing"]["motd"]["value"], "DECEMBER EVENT");
    let detail = pdp(&builder, &Catalog::slot_id(0));
    assert_eq!(experience["activities"], detail["activities"]);
    let card = &fabs[1]["pagedExperiences"]["experiences"][0];
    assert_eq!(card["title"]["value"], "Tbs8 Survival");
    assert_eq!(card["creatorName"], "Tbs8 Team");
    assert_eq!(card["listing"]["displayImage"], image_set("http://x/fetched/cd.png"));
}

#[test]
fn join_names_the_resolved_name() {
    let c = detailed();
    let join = AnswerBuilder::new(&c).join(&Catalog::slot_id(0)).unwrap();
    assert_eq!(join["result"]["destinationInfo"]["experienceName"], "Tbs8 Survival");
    assert_eq!(join["result"]["ipV4Address"], "play.example.net");
    assert_eq!(join["result"]["port"], 19140);
}

fn main_menu_fabs(c: &Catalog) -> Vec<serde_json::Value> {
    let menu = AnswerBuilder::new(c).main_menu();
    let structure = &menu["result"]["layoutStructure"];
    assert_eq!(structure["title"]["value"], "");
    assert_eq!(structure["refreshPolicy"]["timeToLiveInSeconds"], 5);
    structure["body"]["fabs"].as_array().unwrap().clone()
}

#[test]
fn main_menu_lists_the_first_three_servers() {
    let names = ["One", "Two", "Three", "Four"];
    let c = catalog(names.iter().enumerate().map(|(i, n)| record(n, "a.net", 19132 + i as u16)).collect());
    let fabs = main_menu_fabs(&c);
    assert_eq!(fabs.len(), 2);
    let row = &fabs[0];
    assert_eq!(row["$type"], "TileListFab");
    assert_eq!(row["title"]["value"], "Join the action");
    assert_eq!(row["variant"], "row");
    assert_eq!(row["pageableTiles"]["$type"], "PageableTiles");
    let tiles = row["pageableTiles"]["tiles"].as_array().unwrap();
    assert_eq!(tiles.len(), 3);
    for (index, tile) in tiles.iter().enumerate() {
        let id = Catalog::slot_id(index);
        assert_eq!(tile["$type"], "ExperienceTile");
        assert_eq!(tile["experienceId"], id.as_str());
        assert_eq!(tile["title"]["value"], names[index]);
        assert_eq!(tile["creatorName"], "Servers");
        assert_eq!(tile["linksTo"]["id"], AnswerBuilder::detail_page_id(&id).as_str());
        assert_eq!(tile["linksTo"]["type"], "layout");
        assert_eq!(tile["featuredDisplayImage"]["full"]["url"], "http://127.0.0.1:5000/img/card.png");
        assert_eq!(tile["backgroundImage"]["half"]["url"], "http://127.0.0.1:5000/img/bg.png");
        assert_eq!(tile["logoImage"]["quarter"]["url"], "http://127.0.0.1:5000/img/logo.png");
        assert_eq!(tile["motd"][0]["value"], format!("{} motd", names[index]));
        assert_eq!(tile["description"]["value"], format!("{} description", names[index]));
    }
    assert_eq!(fabs[1]["$type"], "ClientDrivenRecentlyPlayedFab");
    assert_eq!(fabs[1]["title"]["value"], "Keep playing");
}

#[test]
fn main_menu_with_one_server_has_one_tile() {
    let fabs = main_menu_fabs(&catalog(vec![record("One", "a.net", 1)]));
    assert_eq!(fabs[0]["pageableTiles"]["tiles"].as_array().unwrap().len(), 1);
    assert_eq!(fabs[1]["$type"], "ClientDrivenRecentlyPlayedFab");
}

#[test]
fn main_menu_without_servers_has_only_keep_playing() {
    let fabs = main_menu_fabs(&catalog(vec![]));
    assert_eq!(fabs.len(), 1);
    assert_eq!(fabs[0]["$type"], "ClientDrivenRecentlyPlayedFab");
}

#[test]
fn fabs_for_the_main_menu_row_ids_give_those_rows() {
    let c = catalog(vec![record("One", "a.net", 1)]);
    let builder = AnswerBuilder::new(&c);
    let rows = main_menu_fabs(&c);
    let join_id = rows[0]["id"].as_str().unwrap();
    let keep_id = rows[1]["id"].as_str().unwrap();
    let answered = builder.fabs(&[join_id, keep_id]);
    let fabs = answered["result"]["fabs"].as_array().unwrap();
    assert_eq!(fabs.len(), 2);
    assert_eq!(fabs[0], rows[0]);
    assert_eq!(fabs[1], rows[1]);
    let unknown = builder.fabs(&["nothing"]);
    let types: Vec<&str> =
        unknown["result"]["fabs"].as_array().unwrap().iter().map(|fab| fab["$type"].as_str().unwrap()).collect();
    assert_eq!(types, ["ExperienceFab", "ExperienceListFab"]);
}
