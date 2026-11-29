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
    /// README documents `version`; `latest_version` is kept for registries written for 0.1.0.
    #[serde(alias = "version")]
    pub latest_version: String,
    pub source: String,
    pub changelog_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_documented_and_legacy_version_field() {
        for field in ["version", "latest_version"] {
            let toml = format!(
                "[[templates]]\nname = \"go\"\ndescription = \"d\"\nsource = \"git+https://x/y\"\n{field} = \"1.4.2\"\n"
            );
            let registry: Registry = toml::from_str(&toml).unwrap();
            assert_eq!(
                registry.templates[0].latest_version, "1.4.2",
                "field: {field}"
            );
        }
    }
}
