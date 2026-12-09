/// The image URLs of one server details object.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailImages {
    pub banner: Option<String>,
    pub background: Option<String>,
    pub logo: Option<String>,
    pub creator: Option<String>,
    pub card: Option<String>,
}
