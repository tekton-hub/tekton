use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::diff::FileStatus;
use crate::output;
use crate::prompt;
use crate::safe_path;

use super::plan::UpdateStep;

/// Writes the step's platform file changes into the project, asking about
/// files the user modified locally.
pub fn apply_files(step: &UpdateStep, project_dir: &Path) -> Result<()> {
    // Validate every destination first, so a refused path cannot leave the step
    // half-written.
    for diff in step
        .file_diffs
        .iter()
        .filter(|diff| diff.status != FileStatus::Unchanged)
    {
        destination(project_dir, &diff.path)?;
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
    Ok(())
}

fn write_platform_file(project_dir: &Path, relative: &str, content: Option<&[u8]>) -> Result<()> {
    let dst = destination(project_dir, relative)?;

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

/// The confined, symlink-free path inside `project_dir` for a platform file.
fn destination(project_dir: &Path, relative: &str) -> Result<PathBuf> {
    let relative = safe_path::relative(Path::new(relative))?;
    safe_path::ensure_no_symlink(project_dir, &relative)?;
    Ok(project_dir.join(relative))
}
