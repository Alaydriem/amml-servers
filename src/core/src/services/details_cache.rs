use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::structs::FetchedImage;

/// Details files and their images on disk, named by a UUID of the URL they came from.
#[derive(Debug, Clone)]
pub struct DetailsCache {
    dir: PathBuf,
}

impl DetailsCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The folder that holds the cached images; the local server serves them from here.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Keeps the bytes of the details file at `url`. A write error leaves the cache as it was.
    pub fn store_file(&self, url: &str, bytes: &[u8]) {
        if std::fs::create_dir_all(&self.dir).is_ok() {
            let _ = std::fs::write(self.dir.join(Self::name(url, "json")), bytes);
        }
    }

    pub fn load_file(&self, url: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(Self::name(url, "json"))).ok()
    }

    /// Keeps `image` and gives its file name in `dir()`. The bytes go to a temporary file that is renamed over the
    /// target, so a reader never sees a half-written image.
    pub fn store_image(&self, url: &str, image: &FetchedImage) -> Option<String> {
        std::fs::create_dir_all(&self.dir).ok()?;
        let name = Self::name(url, image.extension);
        let part = self.dir.join(format!("{name}.part"));
        let written = std::fs::write(&part, &image.bytes).and_then(|()| std::fs::rename(&part, self.dir.join(&name)));
        if written.is_err() {
            let _ = std::fs::remove_file(&part);
            return None;
        }
        Some(name)
    }

    /// The file name of the image kept for `url`, when there is one.
    pub fn cached_image(&self, url: &str) -> Option<String> {
        ["png", "jpg"]
            .into_iter()
            .map(|extension| Self::name(url, extension))
            .find(|name| self.dir.join(name).is_file())
    }

    fn name(url: &str, extension: &str) -> String {
        format!("{}.{extension}", Uuid::new_v5(&Uuid::NAMESPACE_URL, url.as_bytes()))
    }
}
