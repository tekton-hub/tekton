use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::constants::{FILES_DIR, JINJA_ALT_EXT, JINJA_EXT};
use crate::safe_path;
use crate::template::TemplateMode;
use crate::template::render::{is_rendered, render_file_content};

#[derive(Debug, Clone, PartialEq)]
pub enum FileStatus {
    Updated,
    Unchanged,
    LocallyModified,
}

/// File contents are bytes: platform files need not be UTF-8, and comparing
/// lossily decoded text could hide a real local modification.
#[derive(Debug, Clone)]
pub struct FileDiff {
    pub path: String,
    pub status: FileStatus,
    pub template_content: Option<Vec<u8>>,
    pub local_content: Option<Vec<u8>>,
}

pub fn compute(
    old_template_dir: &Path,
    new_template_dir: &Path,
    project_dir: &Path,
    platform_files: &[String],
    vars: &HashMap<String, String>,
    mode: &TemplateMode,
) -> Result<Vec<FileDiff>> {
    let mut diffs = Vec::new();

    for file in platform_files {
        let relative = safe_path::relative(Path::new(file))?;

        let old_content = materialize(old_template_dir, &relative, vars, mode)?;
        let new_content = materialize(new_template_dir, &relative, vars, mode)?;
        let local_content = read_if_exists(&project_dir.join(&relative))?;

        // A local file already equal to the new content needs nothing, e.g. after
        // an interrupted update wrote it but did not record the version.
        let status = if old_content == new_content || local_content == new_content {
            FileStatus::Unchanged
        } else if local_content != old_content {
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

/// The bytes `init` would write for `relative`, or `None` if the template
/// version does not ship that file.
fn materialize(
    template_dir: &Path,
    relative: &Path,
    vars: &HashMap<String, String>,
    mode: &TemplateMode,
) -> Result<Option<Vec<u8>>> {
    let Some(src_file) = find_template_file(template_dir, relative)? else {
        return Ok(None);
    };
    if is_rendered(&src_file, mode) {
        return Ok(Some(render_file_content(&src_file, vars)?.into_bytes()));
    }
    let bytes = std::fs::read(&src_file)
        .with_context(|| format!("failed to read template file: {}", src_file.display()))?;
    Ok(Some(bytes))
}

/// Locates a platform file in a template's `files/`, also trying the `.j2`
/// and `.jinja` source names. A symlink anywhere between the template root and
/// the file is refused: it could pull host files such as SSH keys into the
/// project.
fn find_template_file(template_dir: &Path, relative: &Path) -> Result<Option<PathBuf>> {
    let base = Path::new(FILES_DIR).join(relative);
    let candidates = [
        base.clone(),
        append_ext(&base, JINJA_EXT),
        append_ext(&base, JINJA_ALT_EXT),
    ];
    for candidate in candidates {
        safe_path::ensure_no_symlink(template_dir, &candidate)?;
        let path = template_dir.join(&candidate);
        match std::fs::metadata(&path) {
            Ok(meta) if meta.is_dir() => {
                bail!(
                    "platform_files entries must be files, not directories: {}",
                    relative.display()
                )
            }
            Ok(_) => return Ok(Some(path)),
            // NotADirectory: an ancestor is a file in this version, so the
            // entry simply does not exist here.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                continue;
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("failed to read template file: {}", path.display()));
            }
        }
    }
    Ok(None)
}

fn append_ext(path: &Path, ext: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

/// Only a missing file counts as absent; any other read error is reported, so
/// an unreadable local file is never mistaken for one that can be overwritten.
fn read_if_exists(path: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("failed to read: {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tekton-compute-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, rel: &str, content: &[u8]) {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn diff_one(name: &str, old: &[u8], new: &[u8], local: &[u8]) -> FileDiff {
        let root = tmp_dir(name);
        let (old_dir, new_dir, project) =
            (root.join("old"), root.join("new"), root.join("project"));
        write(&old_dir, "files/ci.yml", old);
        write(&new_dir, "files/ci.yml", new);
        write(&project, "ci.yml", local);

        let mut diffs = compute(
            &old_dir,
            &new_dir,
            &project,
            &["ci.yml".to_string()],
            &HashMap::new(),
            &TemplateMode::Extension,
        )
        .unwrap();
        diffs.remove(0)
    }

    #[test]
    fn plain_file_with_jinja_syntax_is_compared_verbatim() {
        let old = b"run: echo ${{ github.ref }}\n";
        let new = b"run: echo ${{ github.sha }}\n";

        let diff = diff_one("verbatim", old, new, old);

        assert_eq!(diff.status, FileStatus::Updated);
        assert_eq!(diff.template_content.as_deref(), Some(&new[..]));
    }

    #[test]
    fn non_utf8_local_edit_is_detected() {
        let old = b"\xff\x00original";
        let new = b"\xff\x00updated";
        let local = b"\xff\x00edited locally";

        let diff = diff_one("non-utf8", old, new, local);

        assert_eq!(diff.status, FileStatus::LocallyModified);
    }

    #[test]
    fn render_error_in_j2_file_is_fatal() {
        let root = tmp_dir("render-error");
        let (old_dir, new_dir) = (root.join("old"), root.join("new"));
        write(&old_dir, "files/Makefile", b"ok");
        write(&new_dir, "files/Makefile.j2", b"{% if %}");

        let result = compute(
            &old_dir,
            &new_dir,
            &root.join("project"),
            &["Makefile".to_string()],
            &HashMap::new(),
            &TemplateMode::Extension,
        );

        assert!(result.is_err(), "a broken template must not be written raw");
    }
}
