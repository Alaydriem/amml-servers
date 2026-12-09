/// One activity tile of a server details object.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DetailActivity {
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub image: Option<String>,
}
