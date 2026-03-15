use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use toml_edit::{DocumentMut, Item, Table, value};

use super::types::ProjectConfig;
use crate::constants::PROJECT_TOML;

pub fn create(project_dir: &Path, config: &ProjectConfig) -> Result<()> {
    let content = toml::to_string_pretty(config).context("failed to serialize project.toml")?;
    let path = project_dir.join(PROJECT_TOML);
    std::fs::write(&path, content)
        .with_context(|| format!("failed to write: {}", path.display()))
}

pub fn update_version(project_dir: &Path, version: &str) -> Result<()> {
    let path = project_dir.join(PROJECT_TOML);
    let content = std::fs::read_to_string(&path).context("failed to read project.toml")?;

    let mut doc: DocumentMut = content.parse().context("invalid project.toml")?;
    doc["tekton"]["version"] = value(version);

    std::fs::write(&path, doc.to_string())
        .with_context(|| format!("failed to write: {}", path.display()))
}

pub fn update_vars(project_dir: &Path, new_vars: &HashMap<String, String>) -> Result<()> {
    let path = project_dir.join(PROJECT_TOML);
    let content = std::fs::read_to_string(&path).context("failed to read project.toml")?;

    let mut doc: DocumentMut = content.parse().context("invalid project.toml")?;

    if doc.get("vars").is_none() {
        doc["vars"] = Item::Table(Table::new());
    }

    for (k, v) in new_vars {
        doc["vars"][k] = value(v.as_str());
    }

    std::fs::write(&path, doc.to_string())
        .with_context(|| format!("failed to write: {}", path.display()))
}
