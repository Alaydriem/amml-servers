/// Where an image comes from: a file name in the player's images folder, or the key of a fetched image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    Player(String),
    Fetched(String),
}
