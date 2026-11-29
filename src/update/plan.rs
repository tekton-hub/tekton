use std::collections::HashMap;
use std::path::Path;

use anyhow::{Result, ensure};
use semver::Version;

use crate::constants::MIGRATION_MD;
use crate::diff::{FileDiff, TemplateVersion, compute};
use crate::template::{GitSource, TemplateMeta, cache};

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

/// Everything a step diff depends on besides the two versions it spans.
pub struct PlanInputs<'a> {
    pub template_name: &'a str,
    pub project_dir: &'a Path,
    pub source: &'a GitSource,
    /// Version the project is at when the update starts.
    pub start_version: &'a Version,
    /// Variables the project was rendered with at `start_version`.
    pub start_vars: &'a HashMap<String, String>,
    /// Variables every applied version is rendered with (`start_vars` plus
    /// new variables and `--var` overrides).
    pub vars: &'a HashMap<String, String>,
}

/// Plans every step up front against the project as it is now. Later steps
/// assume earlier ones were accepted, so this is a preview only; applying must
/// re-plan each step with [`build_step`] after the previous one is written.
pub fn build(
    inputs: &PlanInputs,
    from_version: &Version,
    to_version: &Version,
    versions: &[Version],
) -> Result<UpdatePlan> {
    let mut steps = Vec::new();
    let mut previous_version = from_version;

    for version in versions {
        steps.push(build_step(inputs, previous_version, version)?);
        previous_version = version;
    }

    Ok(UpdatePlan {
        template_name: inputs.template_name.to_string(),
        from_version: from_version.clone(),
        to_version: to_version.clone(),
        steps,
    })
}

/// Diffs `previous_version` → `version` against the project's current files.
pub fn build_step(
    inputs: &PlanInputs,
    previous_version: &Version,
    version: &Version,
) -> Result<UpdateStep> {
    let old_dir = cache::version_dir(inputs.source, inputs.template_name, previous_version);
    let new_dir = cache::version_dir(inputs.source, inputs.template_name, version);

    ensure!(
        old_dir.exists(),
        "template {} {previous_version} is missing from the cache: {}",
        inputs.template_name,
        old_dir.display()
    );
    // Each side is rendered with its own version's rules, and ownership comes
    // from the version being applied: a file it no longer lists is left alone.
    // The base must be rendered as it was applied: with the stored variables
    // for the starting version, and with the current ones for any version this
    // update applied itself. Otherwise a `--var` change looks like a local edit.
    let base_vars = if previous_version == inputs.start_version {
        inputs.start_vars
    } else {
        inputs.vars
    };
    let old_meta = TemplateMeta::load(&old_dir)?;
    let new_meta = TemplateMeta::load(&new_dir)?;
    let file_diffs = compute(
        TemplateVersion {
            dir: &old_dir,
            mode: &old_meta.template_mode,
            vars: base_vars,
        },
        TemplateVersion {
            dir: &new_dir,
            mode: &new_meta.template_mode,
            vars: inputs.vars,
        },
        inputs.project_dir,
        &new_meta.platform_files,
    )?;

    Ok(UpdateStep {
        version: version.clone(),
        has_migration: new_dir.join(MIGRATION_MD).exists(),
        file_diffs,
    })
}
