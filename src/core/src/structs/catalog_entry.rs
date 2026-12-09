use std::sync::Arc;

use super::{DetailActivity, DetailNews, ImageKind, ImageSource, ServerDetails, ServerRecord, ServerStatus};

/// A kept record with the experience id of its slot, the last status its server answered and its details.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: String,
    pub record: ServerRecord,
    pub status: Option<ServerStatus>,
    pub details: Option<Arc<ServerDetails>>,
}

impl CatalogEntry {
    /// The name: the record's, else the details', else the name the server gives itself.
    pub fn name(&self) -> &str {
        self.text(&self.record.name, |details| details.name.as_deref()).unwrap_or_else(|| self.status_name())
    }

    /// The tagline under the name: the record's own, else the details', else the name the server gives itself.
    pub fn tagline(&self) -> &str {
        self.text(&self.record.motd, |details| details.tagline.as_deref()).unwrap_or_else(|| self.status_name())
    }

    /// The description: the record's, else the details', else empty.
    pub fn description(&self) -> &str {
        self.text(&self.record.description, |details| details.description.as_deref()).unwrap_or("")
    }

    /// The creator name; only details give one.
    pub fn creator(&self) -> Option<&str> {
        self.details.as_deref()?.creator.as_deref()
    }

    /// The image for `kind`. A file the player named wins over the details; a missing banner uses the
    /// background, a missing creator image the logo and a missing card the background.
    pub fn image(&self, kind: ImageKind) -> Option<ImageSource> {
        let details = self.details.as_deref().map(|details| &details.images);
        let player = |file: &Option<String>| file.clone().map(ImageSource::Player);
        let fetched = |url: Option<&String>| url.cloned().map(ImageSource::Fetched);
        let background = || player(&self.record.background).or_else(|| fetched(details?.background.as_ref()));
        let logo = || player(&self.record.logo).or_else(|| fetched(details?.logo.as_ref()));
        match kind {
            ImageKind::Banner => fetched(details.and_then(|images| images.banner.as_ref())).or_else(background),
            ImageKind::Background => background(),
            ImageKind::Logo => logo(),
            ImageKind::Creator => fetched(details.and_then(|images| images.creator.as_ref())).or_else(logo),
            ImageKind::Card => player(&self.record.card)
                .or_else(|| fetched(details.and_then(|images| images.card.as_ref())))
                .or_else(background),
        }
    }

    pub fn news(&self) -> Option<&DetailNews> {
        self.details.as_deref()?.news.as_ref()
    }

    pub fn activities(&self) -> &[DetailActivity] {
        self.details.as_deref().map_or(&[], |details| details.activities.as_slice())
    }

    /// The player counts the server last gave, such as `2 / 50 online`.
    pub fn players_line(&self) -> Option<String> {
        let status = self.status.as_ref()?;
        Some(format!("{} / {} online", status.players, status.max_players))
    }

    /// The card line: the tagline, then the player counts when they are known.
    pub fn card_line(&self) -> String {
        match (self.tagline(), self.players_line()) {
            ("", Some(players)) => players,
            (tagline, Some(players)) => format!("{tagline} · {players}"),
            (tagline, None) => tagline.to_string(),
        }
    }

    // The record's text when it is not blank, else the details' text when it is not blank.
    fn text<'a>(
        &'a self,
        typed: &'a str,
        from_details: impl Fn(&'a ServerDetails) -> Option<&'a str>,
    ) -> Option<&'a str> {
        if !typed.trim().is_empty() {
            return Some(typed);
        }
        self.details.as_deref().and_then(from_details).filter(|text| !text.trim().is_empty())
    }

    fn status_name(&self) -> &str {
        self.status.as_ref().map_or("", |status| status.name.as_str())
    }
}
