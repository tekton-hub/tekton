use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};

use crate::diff::FileStatus;
use crate::hooks;
use crate::output;
use crate::prompt;
use crate::safe_path;

use super::plan::UpdateStep;

pub fn apply_step(
    step: &UpdateStep,
    template_dir: &Path,
    project_dir: &Path,
    vars: &HashMap<String, String>,
    hooks_enabled: bool,
) -> Result<()> {
    if hooks_enabled {
        let pre_hooks = hooks::pre_update(template_dir)?;
        hooks::run_all(&pre_hooks, project_dir, vars)?;
    }

    for diff in &step.file_diffs {
        match diff.status {
            FileStatus::Updated => {
                write_platform_file(project_dir, &diff.path, diff.template_content.as_deref())?;
            }
            FileStatus::LocallyModified => {
                let accept = prompt::resolve_conflict(diff)?;
                if accept {
                    write_platform_file(project_dir, &diff.path, diff.template_content.as_deref())?;
                } else {
                    output::info(&format!("skipped: {}", diff.path));
                }
            }
            FileStatus::Unchanged => {}
        }
    }

    output::show_migration(template_dir);

    if hooks_enabled {
        let post_hooks = hooks::post_update(template_dir)?;
        hooks::run_all(&post_hooks, project_dir, vars)?;
    }

    Ok(())
}

fn write_platform_file(project_dir: &Path, relative: &str, content: Option<&str>) -> Result<()> {
    let relative = safe_path::relative(Path::new(relative))?;
    safe_path::ensure_no_symlink(project_dir, relative)?;
    let dst = project_dir.join(relative);

    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory: {}", parent.display()))?;
    }

    match content {
        Some(c) => {
            std::fs::write(&dst, c).with_context(|| format!("failed to write: {}", dst.display()))
        }
        None => {
            if dst.exists() {
                std::fs::remove_file(&dst)
                    .with_context(|| format!("failed to remove: {}", dst.display()))?;
            }
            Ok(())
        }
    }
}
