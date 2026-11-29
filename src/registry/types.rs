use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Registry {
    #[serde(default)]
    pub templates: Vec<TemplateEntry>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(try_from = "TemplateEntryToml")]
pub struct TemplateEntry {
    pub name: String,
    pub description: String,
    pub latest_version: String,
    pub source: String,
    pub changelog_url: Option<String>,
}

/// On-disk form of a registry entry. README documents `version`; registries
/// written for 0.1.0 use `latest_version`, and may carry both to serve old and
/// new clients, so both are accepted and `version` wins.
#[derive(Deserialize)]
struct TemplateEntryToml {
    name: String,
    description: String,
    version: Option<String>,
    latest_version: Option<String>,
    source: String,
    changelog_url: Option<String>,
}

impl TryFrom<TemplateEntryToml> for TemplateEntry {
    type Error = String;

    fn try_from(raw: TemplateEntryToml) -> Result<Self, Self::Error> {
        crate::safe_path::template_name(&raw.name).map_err(|e| e.to_string())?;
        let latest_version = raw
            .version
            .or(raw.latest_version)
            .ok_or_else(|| format!("template '{}': missing field `version`", raw.name))?;
        Ok(Self {
            name: raw.name,
            description: raw.description,
            latest_version,
            source: raw.source,
            changelog_url: raw.changelog_url,
        })
    }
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

    #[test]
    fn accepts_both_version_fields_preferring_version() {
        let toml = "[[templates]]\nname = \"go\"\ndescription = \"d\"\nsource = \"git+https://x/y\"\nversion = \"2.0.0\"\nlatest_version = \"1.0.0\"\n";
        let registry: Registry = toml::from_str(toml).unwrap();
        assert_eq!(registry.templates[0].latest_version, "2.0.0");
    }

    #[test]
    fn rejects_template_name_with_path_separators() {
        let toml = "[[templates]]\nname = \"../../x\"\ndescription = \"d\"\nsource = \"git+https://x/y\"\nversion = \"1.0.0\"\n";
        assert!(toml::from_str::<Registry>(toml).is_err());
    }
}
