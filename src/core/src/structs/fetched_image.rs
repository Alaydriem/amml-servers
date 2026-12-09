/// An image answer that passed the PNG or JPEG check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchedImage {
    pub bytes: Vec<u8>,
    /// `"png"` or `"jpg"`.
    pub extension: &'static str,
}
