#![forbid(unsafe_code)]

mod errors;
mod services;
mod structs;

pub use errors::{DetailsError, FetchError, ServerError};
pub use services::{AnswerBuilder, DetailsCache, DetailsWatcher, HttpFetcher, LocalServer, StatusProbe, StatusWatcher};
pub use structs::{
    Catalog, CatalogEntry, DetailActivity, DetailImages, DetailNews, DetailsBook, DetailsFile, FetchedImage, ImageKind,
    ImageSource, ServerDetails, ServerRecord, ServerStatus, StatusBook,
};
