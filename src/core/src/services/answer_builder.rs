use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{Catalog, CatalogEntry, ImageKind, ImageSource, ServerRecord};

const LAYOUT_ID: &str = "5c0a7d4e-3b1f-4f6a-9d2e-0a3311000001";
const BANNER_FAB_ID: &str = "5c0a7d4e-3b1f-4f6a-9d2e-0a3311000002";
const LIST_FAB_ID: &str = "PortalsAllServersStaticPreFab";
const MAIN_MENU_ID: &str = "5c0a7d4e-3b1f-4f6a-9d2e-0a3311000003";
const JOIN_ROW_ID: &str = "5c0a7d4e-3b1f-4f6a-9d2e-0a3311000004";
const KEEP_PLAYING_ID: &str = "5c0a7d4e-3b1f-4f6a-9d2e-0a3311000005";
// The servers in the start screen's "Join the action" row.
const JOIN_ROW_TILES: usize = 3;
const CREATOR_ID: &str = "a3311a3311a3311a";
const CREATOR_NAME: &str = "Servers";
const DETAIL_PAGE_PREFIX: &str = "mcd_experiencepdp_";
// The part of a detail page id after the experience id; the game passes the id back unread.
const DETAIL_PAGE_TAG: &str = "c2VydmVycw";
const TTL: u32 = 5;
const MIN_REFRESH: u32 = 5;

/// Builds the answers of the Servers tab calls from a catalog.
pub struct AnswerBuilder<'a> {
    catalog: &'a Catalog,
}

impl<'a> AnswerBuilder<'a> {
    pub fn new(catalog: &'a Catalog) -> Self {
        Self { catalog }
    }

    /// One item per slot, filled or not: the game joins only the ids it read here at start.
    pub fn blob(&self) -> Value {
        let items: Vec<Value> = (0..Catalog::SLOTS)
            .map(|index| {
                let id = Catalog::slot_id(index);
                let entry = self.catalog.find(&id);
                self.blob_item(&id, entry)
            })
            .collect();
        json!({
            "status": "OK",
            "code": 200,
            "data": {
                "Count": items.len(),
                "ConfigurationName": "DEFAULT",
                "Items": items,
            }
        })
    }

    /// The blob items of every slot, empty or not, as one JSON array: what the game must read at start to join a slot.
    pub fn slot_items(&self) -> Value {
        self.blob()["data"]["Items"].clone()
    }

    pub fn layout(&self) -> Value {
        let mut fabs = Vec::new();
        if let Some(banner) = self.catalog.banner() {
            fabs.push(self.banner_fab(banner));
        }
        fabs.push(self.list_fab());
        json!({
            "result": {
                "layoutStructure": {
                    "id": LAYOUT_ID,
                    "title": {"value": ""},
                    "refreshPolicy": Self::refresh_policy(),
                    "body": {"fabs": fabs},
                }
            }
        })
    }

    /// The start screen layout of the Ore UI main menu: the first servers as the "Join the action" row (left out
    /// without servers), then the "Keep playing" row, which the game fills itself.
    pub fn main_menu(&self) -> Value {
        let fabs = self.main_menu_fabs();
        json!({
            "result": {
                "layoutStructure": {
                    "id": MAIN_MENU_ID,
                    "title": {"value": ""},
                    "refreshPolicy": Self::refresh_policy(),
                    "body": {"fabs": fabs},
                }
            }
        })
    }

    fn main_menu_fabs(&self) -> Vec<Value> {
        let mut fabs = Vec::new();
        if !self.catalog.entries().is_empty() {
            fabs.push(self.join_row());
        }
        fabs.push(json!({
            "$type": "ClientDrivenRecentlyPlayedFab",
            "id": KEEP_PLAYING_ID,
            "title": {"value": "Keep playing"},
            "refreshPolicy": Self::refresh_policy(),
        }));
        fabs
    }

    fn join_row(&self) -> Value {
        let tiles: Vec<Value> =
            self.catalog.entries().iter().take(JOIN_ROW_TILES).map(|entry| self.experience_tile(entry)).collect();
        json!({
            "$type": "TileListFab",
            "id": JOIN_ROW_ID,
            "variant": "row",
            "title": {"value": "Join the action"},
            "refreshPolicy": Self::refresh_policy(),
            "pageableTiles": {
                "$type": "PageableTiles",
                "tiles": tiles,
            },
        })
    }

    fn experience_tile(&self, entry: &CatalogEntry) -> Value {
        let mut tile = Map::new();
        tile.insert("$type".into(), json!("ExperienceTile"));
        tile.insert("experienceId".into(), json!(entry.id));
        tile.insert("title".into(), json!({"value": entry.name()}));
        tile.insert("creatorName".into(), json!(Self::creator_name(entry)));
        tile.insert("creatorId".into(), json!(CREATOR_ID));
        tile.insert("linksTo".into(), Self::links_to(entry));
        tile.insert("motd".into(), json!([{"value": entry.card_line()}]));
        tile.insert("description".into(), json!({"value": entry.description()}));
        self.set_image(&mut tile, "featuredDisplayImage", entry.image(ImageKind::Card));
        self.set_image(&mut tile, "backgroundImage", entry.image(ImageKind::Background));
        self.set_image(&mut tile, "logoImage", entry.image(ImageKind::Logo));
        Value::Object(tile)
    }

    /// Our fabs whose id is in `ids`, the main menu rows included; the Servers tab fabs when `ids` is empty or
    /// names none of ours.
    pub fn fabs(&self, ids: &[&str]) -> Value {
        let mut all = Vec::new();
        if let Some(banner) = self.catalog.banner() {
            all.push(self.banner_fab(banner));
        }
        all.push(self.list_fab());
        for id in ids {
            if let Some(entry) = Self::detail_page_experience(id).and_then(|experience| self.catalog.find(experience)) {
                all.push(self.detail_page_fab(entry));
            }
        }
        let wanted: Vec<Value> = all
            .iter()
            .chain(self.main_menu_fabs().iter())
            .filter(|fab| fab["id"].as_str().is_some_and(|id| ids.contains(&id)))
            .cloned()
            .collect();
        let fabs = if wanted.is_empty() { all } else { wanted };
        json!({"result": {"fabs": fabs}})
    }

    /// The layout id of the detail page of `experience_id`, which the banner and cards link to.
    pub fn detail_page_id(experience_id: &str) -> String {
        format!("{DETAIL_PAGE_PREFIX}{experience_id}_{DETAIL_PAGE_TAG}")
    }

    /// The experience id named by a detail page path segment such as `mcd_experiencepdp_<id>_<tag>`.
    pub fn detail_page_experience(segment: &str) -> Option<&str> {
        let rest = segment.strip_prefix(DETAIL_PAGE_PREFIX)?;
        Some(rest.split_once('_').map_or(rest, |(id, _)| id))
    }

    /// The detail page the game opens from the banner or a card, with its Join button.
    pub fn detail_page(&self, experience_id: &str) -> Option<Value> {
        let entry = self.catalog.find(experience_id)?;
        Some(json!({
            "result": {
                "layoutStructure": {
                    "id": Self::detail_page_id(&entry.id),
                    "refreshPolicy": Self::refresh_policy(),
                    "body": {"fabs": [self.detail_page_fab(entry)]},
                }
            }
        }))
    }

    fn detail_page_fab(&self, entry: &CatalogEntry) -> Value {
        let id = Self::detail_page_id(&entry.id);
        let mut pdp = Map::new();
        pdp.insert("experienceId".into(), json!(entry.id));
        pdp.insert("title".into(), json!({"value": entry.name()}));
        pdp.insert("description".into(), json!({"value": entry.description()}));
        pdp.insert("creatorName".into(), json!(Self::creator_name(entry)));
        pdp.insert("activities".into(), self.activities(entry));
        let mut motds = vec![json!({"value": entry.tagline()})];
        if let Some(players) = entry.players_line() {
            motds.push(json!({"value": players}));
        }
        pdp.insert("motds".into(), Value::Array(motds));
        if let Some(news) = entry.news() {
            pdp.insert(
                "news".into(),
                json!({"title": {"value": news.title}, "description": {"value": news.description}}),
            );
        }
        self.set_image(&mut pdp, "backgroundImage", entry.image(ImageKind::Background));
        self.set_image(&mut pdp, "logoImage", entry.image(ImageKind::Logo));
        self.set_image(&mut pdp, "banner", entry.image(ImageKind::Banner));
        self.set_image(&mut pdp, "creatorImage", entry.image(ImageKind::Creator));
        json!({
            "$type": "ExperiencePdpFab",
            "id": id,
            "refreshPolicy": Self::refresh_policy(),
            "experiencePdp": Value::Object(pdp),
        })
    }

    fn creator_name(entry: &CatalogEntry) -> &str {
        entry.creator().unwrap_or(CREATOR_NAME)
    }

    fn activities(&self, entry: &CatalogEntry) -> Value {
        let items = entry.activities().iter().map(|activity| {
            let mut item = Map::new();
            item.insert("title".into(), json!({"value": activity.title}));
            item.insert("subtitle".into(), json!({"value": activity.subtitle}));
            item.insert("description".into(), json!({"value": activity.description}));
            let image = activity.image.clone().map(ImageSource::Fetched);
            self.set_image(&mut item, "image", image);
            Value::Object(item)
        });
        Value::Array(items.collect())
    }

    fn links_to(entry: &CatalogEntry) -> Value {
        json!({"id": Self::detail_page_id(&entry.id), "type": "layout"})
    }

    pub fn join(&self, experience_id: &str) -> Option<Value> {
        let entry = self.catalog.find(experience_id)?;
        Some(json!({
            "result": {
                "networkProtocol": "NetherNet",
                "ipV4Address": entry.record.host,
                "port": entry.record.port,
                "destinationInfo": {
                    "creatorId": CREATOR_ID,
                    "experienceId": entry.id,
                    "experienceName": entry.name(),
                }
            }
        }))
    }

    /// The player count of each listed server whose status is known.
    pub fn player_counts(&self) -> Value {
        let counts: Vec<Value> = self
            .catalog
            .entries()
            .iter()
            .filter_map(|entry| {
                let status = entry.status.as_ref()?;
                Some(json!({"experienceId": entry.id, "playerCount": status.players}))
            })
            .collect();
        json!({"result": counts})
    }

    fn refresh_policy() -> Value {
        json!({
            "timeToLiveInSeconds": TTL,
            "events": [],
            "minRefreshDelayInSeconds": MIN_REFRESH,
        })
    }

    fn image(&self, source: &ImageSource) -> Value {
        let url = self.catalog.image_url(source);
        json!({
            "full": {"url": url},
            "half": {"url": url},
            "quarter": {"url": url},
        })
    }

    fn set_image(&self, target: &mut Map<String, Value>, key: &str, source: Option<ImageSource>) {
        if let Some(source) = source {
            target.insert(key.to_string(), self.image(&source));
        }
    }

    fn listing(&self, entry: &CatalogEntry) -> Value {
        let mut listing = Map::new();
        self.set_image(&mut listing, "displayImage", entry.image(ImageKind::Card));
        listing.insert("motd".into(), json!({"value": entry.card_line()}));
        Value::Object(listing)
    }

    fn banner_fab(&self, entry: &CatalogEntry) -> Value {
        let mut experience = Map::new();
        experience.insert("experienceId".into(), json!(entry.id));
        experience.insert("mode".into(), json!("Public"));
        experience.insert("title".into(), json!({"value": entry.name()}));
        experience.insert("creatorName".into(), json!(Self::creator_name(entry)));
        experience.insert("creatorId".into(), json!(CREATOR_ID));
        experience.insert("linksTo".into(), Self::links_to(entry));
        experience.insert("description".into(), json!({"value": entry.description()}));
        experience.insert("activities".into(), self.activities(entry));
        experience.insert("listing".into(), self.listing(entry));
        self.set_image(&mut experience, "backgroundImage", entry.image(ImageKind::Background));
        self.set_image(&mut experience, "logoImage", entry.image(ImageKind::Logo));
        json!({
            "$type": "ExperienceFab",
            "id": BANNER_FAB_ID,
            "variant": "feature-play",
            "title": {"value": entry.name()},
            "refreshPolicy": Self::refresh_policy(),
            "experience": Value::Object(experience),
        })
    }

    fn list_fab(&self) -> Value {
        let experiences: Vec<Value> = self
            .catalog
            .entries()
            .iter()
            .map(|entry| {
                json!({
                    "experienceId": entry.id,
                    "mode": "Public",
                    "title": {"value": entry.name()},
                    "creatorName": Self::creator_name(entry),
                    "creatorId": CREATOR_ID,
                    "linksTo": Self::links_to(entry),
                    "listing": self.listing(entry),
                })
            })
            .collect();
        json!({
            "$type": "ExperienceListFab",
            "id": LIST_FAB_ID,
            "variant": "grid",
            "title": {"value": "My servers"},
            "refreshPolicy": Self::refresh_policy(),
            "pagedExperiences": {
                "$type": "PageableExperiences",
                "experiences": experiences,
            },
        })
    }

    fn image_entry(&self, tag: &str, slot_id: &str, file: &str) -> Value {
        let id = Uuid::new_v5(&Uuid::parse_str(slot_id).unwrap_or_default(), tag.as_bytes());
        json!({
            "Tag": tag,
            "Id": id.to_string(),
            "Type": tag,
            "Url": self.catalog.image_url(&ImageSource::Player(file.to_string())),
        })
    }

    // An empty slot is listed with no name, address or images.
    fn blob_item(&self, id: &str, entry: Option<&CatalogEntry>) -> Value {
        let empty = ServerRecord::default();
        let record = entry.map_or(&empty, |entry| &entry.record);
        let mut images = Vec::new();
        let sources = [("Thumbnail", &record.card), ("Icon", &record.logo), ("Banner", &record.background)];
        for (tag, file) in sources {
            if let Some(file) = file {
                images.push(self.image_entry(tag, id, file));
            }
        }
        let host = &record.host;
        let name = entry.map_or("", |entry| entry.name());
        let description = entry.map_or("", |entry| entry.description());
        json!({
            "Id": id,
            "Type": "catalogItem",
            "AlternateIds": [],
            "Title": {"NEUTRAL": name, "neutral": name},
            "Description": {"NEUTRAL": description, "neutral": description},
            "ContentType": "3PP_V2.0",
            "Platforms": ["uwp.store", "title.bedrockvanilla"],
            "Tags": [],
            "CreationDate": "2026-02-01T00:00:00Z",
            "LastModifiedDate": "2026-05-13T16:40:40.601Z",
            "StartDate": "2026-04-01T00:00:00Z",
            "Contents": [],
            "Images": images,
            "ItemReferences": [],
            "DisplayProperties": {
                "experienceId": id,
                "creatorName": CREATOR_NAME,
                "url": host,
                "port": record.port,
                "minClientVersion": "1.6.0",
                "maxClientVersion": "9.9.99",
                "requireXBL": "True",
                "availableGames": [],
                "news": "",
                "newsTitle": "",
                "originalCreatorId": CREATOR_ID,
                "storePageId": "a3311a33-11a3-311a-3311-a3311a3311a3",
                "whitelistUrl": host,
                "allowListUrl": host,
                "requiredExperiments": [],
            },
            "IsStackable": false,
            "CreatorEntityKey": {
                "Id": CREATOR_ID,
                "Type": "master_player_account",
                "TypeString": "master_player_account",
            },
            "IsHydrated": false,
            "Keywords": {},
        })
    }
}
