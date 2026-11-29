use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use minijinja::Environment;

use crate::constants::{FILES_DIR, JINJA_ALT_EXT, JINJA_EXT};
use crate::safe_path;

#[derive(Debug, Clone, PartialEq)]
pub enum FileStatus {
    Updated,
    Unchanged,
    LocallyModified,
}

#[derive(Debug, Clone)]
pub struct FileDiff {
    pub path: String,
    pub status: FileStatus,
    pub template_content: Option<String>,
    pub local_content: Option<String>,
}

pub fn compute(
    old_template_dir: &Path,
    new_template_dir: &Path,
    project_dir: &Path,
    platform_files: &[String],
    vars: &HashMap<String, String>,
) -> Result<Vec<FileDiff>> {
    let mut diffs = Vec::new();

    for file in platform_files {
        let local_path = project_dir.join(safe_path::relative(Path::new(file))?);

        let old_content = read_template_file(old_template_dir, file).map(|c| render(&c, vars));
        let new_content = read_template_file(new_template_dir, file).map(|c| render(&c, vars));
        let local_content = read_optional(&local_path);

        if old_content == new_content {
            diffs.push(FileDiff {
                path: file.clone(),
                status: FileStatus::Unchanged,
                template_content: new_content,
                local_content,
            });
            continue;
        }

        let is_locally_modified = local_content.as_deref() != old_content.as_deref();

        let status = if is_locally_modified {
            FileStatus::LocallyModified
        } else {
            FileStatus::Updated
        };

        diffs.push(FileDiff {
            path: file.clone(),
            status,
            template_content: new_content,
            local_content,
        });
    }

    Ok(diffs)
}

/// Read a platform file from a template directory, trying .j2 and .jinja extensions if needed.
fn read_template_file(template_dir: &Path, file: &str) -> Option<String> {
    let base = template_dir.join(FILES_DIR).join(file);
    read_optional(&base)
        .or_else(|| read_optional(&append_ext(&base, JINJA_EXT)))
        .or_else(|| read_optional(&append_ext(&base, JINJA_ALT_EXT)))
}

fn append_ext(path: &Path, ext: &str) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(ext);
    std::path::PathBuf::from(s)
}

fn render(content: &str, vars: &HashMap<String, String>) -> String {
    let mut env = Environment::new();
    if env.add_template("t", content).is_err() {
        return content.to_string();
    }
    env.get_template("t")
        .and_then(|t| t.render(vars))
        .unwrap_or_else(|_| content.to_string())
}

fn read_optional(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}
