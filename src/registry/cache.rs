use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use super::types::Registry;
use crate::constants::{xdg_cache_dir, APP_NAME, CACHE_REGISTRIES_DIR};

const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

pub fn load(url: &str, ttl_seconds: u64) -> Option<Registry> {
    let toml_path = cache_path(url);
    let ts_path = timestamp_path(url);

    if !toml_path.exists() || !ts_path.exists() {
        return None;
    }

    if is_expired(&ts_path, ttl_seconds) {
        return None;
    }

    let content = std::fs::read_to_string(&toml_path).ok()?;
    toml::from_str(&content).ok()
}

pub fn save(url: &str, registry: &Registry) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).context("failed to create registry cache directory")?;

    let content = toml::to_string(registry).context("failed to serialize registry")?;
    std::fs::write(cache_path(url), content).context("failed to write registry cache")?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
        .to_string();
    std::fs::write(timestamp_path(url), now).context("failed to write registry timestamp")?;

    Ok(())
}


fn is_expired(ts_path: &PathBuf, ttl_seconds: u64) -> bool {
    let content = match std::fs::read_to_string(ts_path) {
        Ok(c) => c,
        Err(_) => return true,
    };
    let ts: u64 = match content.trim().parse() {
        Ok(t) => t,
        Err(_) => return true,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    now.saturating_sub(ts) > ttl_seconds
}

fn cache_dir() -> PathBuf {
    xdg_cache_dir().join(APP_NAME).join(CACHE_REGISTRIES_DIR)
}

fn cache_path(url: &str) -> PathBuf {
    cache_dir().join(format!("{}.toml", url_hash(url)))
}

fn timestamp_path(url: &str) -> PathBuf {
    cache_dir().join(format!("{}.timestamp", url_hash(url)))
}

fn url_hash(url: &str) -> String {
    let mut hash: u64 = FNV_OFFSET_BASIS;
    for byte in url.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    format!("{hash:016x}")
}
