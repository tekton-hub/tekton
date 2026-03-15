use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Registry {
    #[serde(default)]
    pub templates: Vec<TemplateEntry>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TemplateEntry {
    pub name: String,
    pub description: String,
    pub latest_version: String,
    pub source: String,
    pub changelog_url: Option<String>,
}
