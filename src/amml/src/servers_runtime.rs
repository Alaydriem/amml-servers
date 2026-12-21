use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use amml_api::Ctx;
use servers_core::{
    AnswerBuilder, Catalog, DetailsBook, DetailsCache, DetailsWatcher, HttpFetcher, LocalServer, StatusProbe,
    StatusWatcher,
};

use crate::{ServersConfig, SourceMode};

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
// A little longer than a probe: a details file is a whole body, not one packet
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
// An image can be 10 MB, so it gets far longer than a details file
const IMAGE_TIMEOUT: Duration = Duration::from_secs(60);
const STATUS_INTERVAL: Duration = Duration::from_secs(30);
const DETAILS_INTERVAL: Duration = Duration::from_secs(600);

/// The listener and the Servers tab source of one enabled mod. `apply` makes both follow the settings; `refresh`
/// takes in details that arrived since.
pub struct ServersRuntime {
    images: PathBuf,
    cache: PathBuf,
    server: Option<LocalServer>,
    watcher: Option<StatusWatcher>,
    details: Option<DetailsWatcher>,
    book: DetailsBook,
    config: ServersConfig,
    built: u64,
    watched: BTreeSet<String>,
    reported: HashSet<String>,
    refused_items: HashMap<String, usize>,
    current: String,
    refused: Option<String>,
    catalog_held: bool,
    // The main menu setting the loader last took for the current source; `None` until sent for it.
    main_menu: Option<bool>,
}

impl ServersRuntime {
    /// `images` holds the player's images; `cache` holds the details files and the images fetched for them.
    pub fn new(images: PathBuf, cache: PathBuf) -> Self {
        Self {
            images,
            cache,
            server: None,
            watcher: None,
            details: None,
            book: DetailsBook::new(),
            config: ServersConfig::default(),
            built: 0,
            watched: BTreeSet::new(),
            reported: HashSet::new(),
            refused_items: HashMap::new(),
            current: String::new(),
            refused: None,
            catalog_held: false,
            main_menu: None,
        }
    }

    pub fn listening(&self) -> bool {
        self.server.is_some()
    }

    /// Brings the listener and the source in line with `config`. The source changes first, so the loader never
    /// points at a listener that is gone.
    pub fn apply(&mut self, ctx: &Ctx, config: &ServersConfig) {
        self.hold_catalog(ctx, true);
        self.config = config.clone();
        let serving = match config.source.mode {
            SourceMode::Url => !config.source.url.trim().is_empty(),
            SourceMode::List => !config.catalog(String::new()).entries().is_empty(),
        };
        let wanted = if serving { self.serve(ctx) } else { String::new() };
        self.publish(ctx, wanted, config.source.mode);
        self.publish_main_menu(ctx);
        if !serving {
            self.stop();
        }
    }

    // Tells the loader whether the start screen's `MainMenu` layout goes to the source, once per source and change.
    // Without a source there is nothing to send: the loader ended the setting with the source.
    fn publish_main_menu(&mut self, ctx: &Ctx) {
        if self.current.is_empty() {
            self.main_menu = None;
            return;
        }
        let wanted = self.config.main_menu;
        if self.main_menu == Some(wanted) {
            return;
        }
        self.main_menu = Some(wanted);
        let routed = if wanted { "true" } else { "false" };
        match ctx.network().set_main_menu(wanted) {
            Ok(()) => ctx.log().info("main menu", &[("routed", routed)]),
            Err(error) => ctx.log().warn("main menu not changed", &[("error", &format!("{error:?}"))]),
        }
    }

    /// Rebuilds the catalog when the details book changed since the last build.
    pub fn refresh(&mut self, ctx: &Ctx) {
        if self.server.is_some() && self.book.version() != self.built {
            self.rebuild(ctx);
        }
    }

    /// Whether the slot ids are in the game's startup catalog.
    pub fn catalog_held(&self) -> bool {
        self.catalog_held
    }

    // The ids of every slot go into the game's own catalog, so a slot stays joinable whatever the tab shows later,
    // in either mode and however often the mod is switched off and on. Switching off (`withdraw`) keeps them.
    fn hold_catalog(&mut self, ctx: &Ctx, wanted: bool) {
        if wanted == self.catalog_held {
            return;
        }
        let items = if wanted {
            AnswerBuilder::new(&Catalog::new(Vec::new(), String::new())).slot_items().to_string()
        } else {
            String::new()
        };
        match ctx.network().set_server_catalog(&items) {
            Ok(()) => {
                self.catalog_held = wanted;
                let slots = Catalog::SLOTS.to_string();
                if wanted {
                    ctx.log().info("slots added to the game catalog", &[("slots", &slots)]);
                }
            }
            Err(error) => ctx.log().warn("game catalog not changed", &[("error", &format!("{error:?}"))]),
        }
    }

    /// Withdraws the source, then stops the listener. The slot ids stay in the game's catalog.
    pub fn withdraw(&mut self, ctx: &Ctx) {
        self.publish(ctx, String::new(), SourceMode::List);
        self.stop();
    }

    fn stop(&mut self) {
        self.watcher = None;
        self.details = None;
        self.server = None;
        self.watched.clear();
        self.reported.clear();
        self.refused_items.clear();
        self.built = 0;
    }

    // The base of the listener, started with its watchers when it is not running, or an empty base when it cannot start.
    fn serve(&mut self, ctx: &Ctx) -> String {
        if self.server.is_none() && !self.start(ctx) {
            return String::new();
        }
        self.rebuild(ctx);
        self.server.as_ref().map(LocalServer::base).unwrap_or_default()
    }

    fn start(&mut self, ctx: &Ctx) -> bool {
        // The folder may not exist before the first image is added
        let _ = std::fs::create_dir_all(&self.images);
        let server = match LocalServer::start(self.images.clone(), self.cache.clone()) {
            Ok(server) => server,
            Err(error) => {
                ctx.log().warn("listener not started", &[("error", &error.to_string())]);
                return false;
            }
        };
        match StatusWatcher::start(server.statuses(), StatusProbe::new(PROBE_TIMEOUT), STATUS_INTERVAL) {
            Ok(watcher) => self.watcher = Some(watcher),
            Err(error) => ctx.log().warn("status watcher not started", &[("error", &error.to_string())]),
        }
        let fetcher = HttpFetcher::new(FETCH_TIMEOUT, IMAGE_TIMEOUT);
        match DetailsWatcher::start(self.book.clone(), fetcher, DetailsCache::new(self.cache.clone()), DETAILS_INTERVAL)
        {
            Ok(watcher) => self.details = Some(watcher),
            Err(error) => ctx.log().warn("details watcher not started", &[("error", &error.to_string())]),
        }
        self.server = Some(server);
        true
    }

    // Builds the catalog of the current settings and details, gives it to the listener, and points both watchers at it.
    fn rebuild(&mut self, ctx: &Ctx) {
        let Some(server) = &self.server else { return };
        let base = server.base();
        let version = self.book.version();
        let mut skipped = 0;
        let (catalog, urls) = match self.config.source.mode {
            SourceMode::Url => {
                let url = self.config.source.url.trim().to_string();
                let catalog = match self.book.get(&url) {
                    Some(file) => Catalog::from_list(&file, base),
                    None => Catalog::new(Vec::new(), base),
                };
                skipped = catalog.skipped();
                (catalog, vec![url])
            }
            SourceMode::List => {
                let urls = self.config.servers.iter().filter_map(|record| record.details_url.clone()).collect();
                (self.config.catalog(base).with_details(&self.book), urls)
            }
        };
        if catalog.dropped() > 0 {
            let dropped = catalog.dropped().to_string();
            let slots = Catalog::SLOTS.to_string();
            ctx.log().warn("servers left out", &[("dropped", &dropped), ("slots", &slots)]);
        }
        if let Some(watcher) = &self.watcher {
            let targets =
                catalog.entries().iter().map(|entry| (entry.record.host.clone(), entry.record.port)).collect();
            watcher.watch(targets);
        }
        server.replace(catalog);
        self.built = version;
        self.report_problems(ctx, &urls);
        self.report_refused(ctx, &urls, skipped);
        // A watch fetches every URL again, so it is sent only when the set of URLs changed
        let set: BTreeSet<String> = urls.into_iter().collect();
        if set != self.watched {
            if let Some(details) = &self.details {
                details.watch(set.iter().cloned().collect());
            }
            self.watched = set;
        }
    }

    // One warning for each URL that stops working, none until it has worked again.
    fn report_problems(&mut self, ctx: &Ctx, urls: &[String]) {
        self.reported.retain(|url| urls.contains(url));
        for url in urls {
            match self.book.problem(url) {
                Some(problem) => {
                    if self.reported.insert(url.clone()) {
                        ctx.log().warn("details not read", &[("url", url), ("error", &problem)]);
                    }
                }
                None => {
                    self.reported.remove(url);
                }
            }
        }
    }

    // One warning for each URL and count of refused items: the items of its file that were refused, and in url mode
    // the list items left out for want of a host or a port. None again until the count changes.
    fn report_refused(&mut self, ctx: &Ctx, urls: &[String], skipped: usize) {
        self.refused_items.retain(|url, _| urls.contains(url));
        for url in urls {
            let refused = self.book.get(url).map_or(0, |file| file.refused) + skipped;
            if refused == 0 {
                self.refused_items.remove(url);
            } else if self.refused_items.insert(url.clone(), refused) != Some(refused) {
                ctx.log().warn("servers refused", &[("url", url), ("refused", &refused.to_string())]);
            }
        }
    }

    fn publish(&mut self, ctx: &Ctx, wanted: String, mode: SourceMode) {
        if wanted == self.current {
            return;
        }
        let log = ctx.log();
        match ctx.network().set_server_list_source(&wanted) {
            Ok(()) => {
                self.refused = None;
                self.main_menu = None;
                self.current = wanted.clone();
                match (wanted.is_empty(), mode) {
                    (true, _) => log.info("source withdrawn", &[]),
                    (false, SourceMode::Url) => log.info("source set", &[("mode", "url"), ("base", &wanted)]),
                    (false, SourceMode::List) => log.info("source set", &[("mode", "list"), ("base", &wanted)]),
                }
            }
            Err(error) => {
                if self.refused.as_deref() != Some(wanted.as_str()) {
                    log.warn("source refused", &[("error", &format!("{error:?}"))]);
                    self.refused = Some(wanted);
                }
                if !self.current.is_empty() && ctx.network().set_server_list_source("").is_ok() {
                    self.current.clear();
                    log.info("source withdrawn", &[]);
                }
            }
        }
    }
}
