use serde::Deserialize;

const DEFAULT_CACHE_TTL_SECONDS: u64 = 3600;

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub registries: Vec<RegistryEntry>,
    pub templates: Vec<InlineTemplate>,
    pub cache_ttl_seconds: u64,
    pub hooks_enabled: bool,
    pub on_dirty_repo: DirtyRepoBehavior,
    pub netrc_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            registries: Vec::new(),
            templates: Vec::new(),
            cache_ttl_seconds: DEFAULT_CACHE_TTL_SECONDS,
            hooks_enabled: true,
            on_dirty_repo: DirtyRepoBehavior::Abort,
            netrc_path: None,
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct RegistryEntry {
    pub url: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct InlineTemplate {
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, Default, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum DirtyRepoBehavior {
    #[default]
    Abort,
    Warn,
    Ignore,
}
