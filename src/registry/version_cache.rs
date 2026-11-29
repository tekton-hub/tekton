use std::path::PathBuf;

use anyhow::Result;
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::constants::{APP_NAME, CACHE_TEMPLATES_DIR, xdg_cache_dir};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionEntry {
    pub version: String,
    pub date: String,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    versions: Vec<VersionEntry>,
}

pub fn load(name: &str) -> Option<Vec<VersionEntry>> {
    let content = std::fs::read_to_string(cache_path(name)).ok()?;
    let cache: Cache = toml::from_str(&content).ok()?;
    if cache.versions.is_empty() {
        return None;
    }
    Some(cache.versions)
}

pub fn save(name: &str, entries: &[VersionEntry]) -> Result<()> {
    let path = cache_path(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let cache = Cache {
        versions: entries.to_vec(),
    };
    std::fs::write(&path, toml::to_string(&cache)?)?;
    Ok(())
}

pub fn latest_version(name: &str) -> Option<String> {
    load(name)?
        .into_iter()
        .filter_map(|e| Version::parse(&e.version).ok().map(|v| (v, e.date)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(v, _)| v.to_string())
}

fn cache_path(name: &str) -> PathBuf {
    xdg_cache_dir()
        .join(APP_NAME)
        .join(CACHE_TEMPLATES_DIR)
        .join(format!("{name}.version.toml"))
}
