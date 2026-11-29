use std::collections::HashMap;
use std::path::Path;

use anyhow::{Result, ensure};
use semver::Version;

use crate::constants::MIGRATION_MD;
use crate::diff::{FileDiff, compute};

#[derive(Debug)]
pub struct UpdateStep {
    pub version: Version,
    pub file_diffs: Vec<FileDiff>,
    pub has_migration: bool,
}

#[derive(Debug)]
pub struct UpdatePlan {
    pub template_name: String,
    pub from_version: Version,
    pub to_version: Version,
    pub steps: Vec<UpdateStep>,
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    template_name: &str,
    from_version: &Version,
    to_version: &Version,
    versions: &[Version],
    project_dir: &Path,
    template_cache_root: &Path,
    platform_files: &[String],
    vars: &HashMap<String, String>,
) -> Result<UpdatePlan> {
    let mut steps = Vec::new();
    let mut previous_version = from_version.clone();

    for version in versions {
        let old_dir = template_cache_root
            .join(template_name)
            .join(previous_version.to_string());
        let new_dir = template_cache_root
            .join(template_name)
            .join(version.to_string());

        ensure!(
            old_dir.exists(),
            "template {template_name} {previous_version} is missing from the cache: {}",
            old_dir.display()
        );
        let file_diffs = compute(&old_dir, &new_dir, project_dir, platform_files, vars)?;

        let has_migration = new_dir.join(MIGRATION_MD).exists();

        steps.push(UpdateStep {
            version: version.clone(),
            file_diffs,
            has_migration,
        });

        previous_version = version.clone();
    }

    Ok(UpdatePlan {
        template_name: template_name.to_string(),
        from_version: from_version.clone(),
        to_version: to_version.clone(),
        steps,
    })
}
