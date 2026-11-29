use std::path::Path;

use anyhow::{Context, Result};

use super::types::ProjectConfig;
use crate::constants::PROJECT_TOML;

pub fn load(project_dir: &Path) -> Result<ProjectConfig> {
    let path = project_dir.join(PROJECT_TOML);
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("'{}' not found — is this a tekton project?", path.display()))?;
    let config: ProjectConfig = toml::from_str(&content).context("invalid project.toml")?;
    crate::safe_path::template_name(&config.tekton.template).context("invalid project.toml")?;
    Ok(config)
}
