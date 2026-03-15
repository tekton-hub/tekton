use std::path::Path;

use anyhow::Result;

use super::types::{Hook, HookFile};
use crate::constants::{POST_INIT_HOOKS, POST_UPDATE_HOOKS, PRE_INIT_HOOKS, PRE_UPDATE_HOOKS};

pub fn load(template_dir: &Path, filename: &str) -> Result<Vec<Hook>> {
    let path = template_dir.join(filename);

    if !path.exists() {
        return Ok(vec![]);
    }

    let content = std::fs::read_to_string(&path)?;
    let file: HookFile = toml::from_str(&content)?;
    Ok(file.hooks)
}

pub fn pre_init(template_dir: &Path) -> Result<Vec<Hook>> {
    load(template_dir, PRE_INIT_HOOKS)
}

pub fn post_init(template_dir: &Path) -> Result<Vec<Hook>> {
    load(template_dir, POST_INIT_HOOKS)
}

pub fn pre_update(template_dir: &Path) -> Result<Vec<Hook>> {
    load(template_dir, PRE_UPDATE_HOOKS)
}

pub fn post_update(template_dir: &Path) -> Result<Vec<Hook>> {
    load(template_dir, POST_UPDATE_HOOKS)
}
