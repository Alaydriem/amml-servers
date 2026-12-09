use std::sync::Arc;

use uuid::Uuid;

use super::{CatalogEntry, DetailsBook, DetailsFile, ImageSource, ServerDetails, ServerRecord, StatusBook};

const NAMESPACE: Uuid = Uuid::from_u128(0xa3e1c0de_0000_4000_8000_0000000a3311);

/// The records of the Servers tab, filtered and placed in fixed slots.
///
/// The game reads the experience ids of the discovery blob once, at start, and joins only ids it read then. A
/// slot keeps its id whatever server is in it, so a server added, changed or moved later can still be joined.
#[derive(Debug, Clone)]
pub struct Catalog {
    entries: Vec<CatalogEntry>,
    base: String,
    dropped: usize,
    skipped: usize,
}

impl Catalog {
    /// How many servers the tab can list.
    pub const SLOTS: usize = 16;

    /// Keeps records with a host and a port, in order, in the first free slot; a later record with the same host
    /// and port as an earlier one is dropped, and so is every record after the last slot.
    pub fn new(records: Vec<ServerRecord>, base: String) -> Self {
        Self::place(records.into_iter().map(|record| (record, None)), base)
    }

    /// One entry per server of a list file that has a host, placed by the same rules as `new`. The record holds
    /// the host and port only; everything else comes from the details.
    pub fn from_list(file: &DetailsFile, base: String) -> Self {
        let items = file.servers.iter().map(|server| {
            let record = ServerRecord {
                host: server.host.clone().unwrap_or_default(),
                port: server.port,
                ..ServerRecord::default()
            };
            (record, Some(Arc::new(server.clone())))
        });
        Self::place(items, base)
    }

    fn place(items: impl Iterator<Item = (ServerRecord, Option<Arc<ServerDetails>>)>, base: String) -> Self {
        let mut entries: Vec<CatalogEntry> = Vec::new();
        let mut dropped = 0;
        let mut skipped = 0;
        for (record, details) in items {
            if record.host.is_empty() || record.port == 0 {
                skipped += 1;
                continue;
            }
            let same = |entry: &CatalogEntry| {
                entry.record.port == record.port && entry.record.host.eq_ignore_ascii_case(&record.host)
            };
            if entries.iter().any(same) {
                continue;
            }
            if entries.len() == Self::SLOTS {
                dropped += 1;
                continue;
            }
            entries.push(CatalogEntry { id: Self::slot_id(entries.len()), record, status: None, details });
        }
        Self { entries, base: base.trim_end_matches('/').to_string(), dropped, skipped }
    }

    /// The experience id of slot `index`.
    pub fn slot_id(index: usize) -> String {
        Uuid::new_v5(&NAMESPACE, format!("slot:{index}").as_bytes()).to_string()
    }

    /// This catalog with each entry's last known status from `book`.
    pub fn with_statuses(&self, book: &StatusBook) -> Self {
        let mut next = self.clone();
        for entry in &mut next.entries {
            entry.status = book.get(&entry.record.host, entry.record.port);
        }
        next
    }

    /// This catalog with each entry's details: the first server of the file the record's details URL names.
    pub fn with_details(&self, book: &DetailsBook) -> Self {
        let mut next = self.clone();
        for entry in &mut next.entries {
            if let Some(url) = &entry.record.details_url {
                entry.details = book.get(url).and_then(|file| file.servers.first().cloned().map(Arc::new));
            }
        }
        next
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    /// Records left out because every slot was taken.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// Records left out because they have no host or a port of 0.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    pub fn find(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// The banner record: the first entry.
    pub fn banner(&self) -> Option<&CatalogEntry> {
        self.entries.first()
    }

    pub fn image_url(&self, source: &ImageSource) -> String {
        match source {
            ImageSource::Player(file) => format!("{}/img/{}", self.base, file),
            ImageSource::Fetched(file) => format!("{}/fetched/{}", self.base, file),
        }
    }
}
