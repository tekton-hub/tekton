//! Confinement of template-controlled paths to their root directory.
//!
//! Templates are fetched from remote repositories and are not trusted: a
//! `platform_files` entry, a rendered dynamic path, a template name, or a
//! symlink must never let tekton read or write outside the project, template,
//! or cache directory it operates on.

use std::path::{Component, Path, PathBuf};

use anyhow::{Result, bail};

use crate::constants::GIT_DIR;

/// Accepts a path only if it is made of plain names, so joining it onto a
/// root stays inside. Harmless `.` components are dropped; `..`, root and
/// prefix components are rejected, as is a path that is empty once normalized.
pub fn relative(path: &Path) -> Result<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            // Writing into a repository's .git (e.g. .git/hooks/pre-commit) would run
            // template code on the next commit, bypassing --no-hooks. Compared
            // case-insensitively because .GIT is .git on macOS and Windows.
            Component::Normal(name) if name.eq_ignore_ascii_case(GIT_DIR) => {
                bail!(
                    "unsafe path '{}': templates must not write into {GIT_DIR}",
                    path.display()
                )
            }
            Component::Normal(name) => normalized.push(name),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!(
                    "unsafe path '{}': template paths must be relative and must not contain '..'",
                    path.display()
                )
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        bail!("unsafe path '{}': path is empty", path.display());
    }
    Ok(normalized)
}

/// Accepts a template name only if it is a single plain path component, since
/// names become directory names inside the cache.
pub fn template_name(name: &str) -> Result<&str> {
    let mut components = Path::new(name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(name),
        _ => bail!("invalid template name '{name}': must be a single path component"),
    }
}

/// Fails if `root/relative`, or any directory between `root` and it, is a
/// symlink, so a read or write through that path cannot be redirected
/// outside `root`.
pub fn ensure_no_symlink(root: &Path, relative: &Path) -> Result<()> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        let is_symlink = std::fs::symlink_metadata(&current)
            .map(|meta| meta.file_type().is_symlink())
            .unwrap_or(false);
        if is_symlink {
            bail!("refusing to follow symlink: {}", current.display());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_and_normalizes_plain_relative_paths() {
        let cases = [
            ("Makefile", "Makefile"),
            (".github/workflows/ci.yml", ".github/workflows/ci.yml"),
            ("./Dockerfile", "Dockerfile"),
            ("./cmd/./main.go", "cmd/main.go"),
        ];
        for (input, expected) in cases {
            assert_eq!(relative(Path::new(input)).unwrap(), Path::new(expected));
        }
    }

    #[test]
    fn rejects_paths_that_leave_the_root() {
        for unsafe_path in ["", ".", "../x", "a/../../x", "x/..", "/etc/passwd"] {
            assert!(
                relative(Path::new(unsafe_path)).is_err(),
                "accepted unsafe path: {unsafe_path:?}"
            );
        }
    }

    #[test]
    fn rejects_paths_into_git_dir() {
        for git_path in [
            ".git/hooks/pre-commit",
            ".GIT/config",
            "sub/.git/hooks/x",
            "./.git",
        ] {
            assert!(
                relative(Path::new(git_path)).is_err(),
                "accepted path into .git: {git_path:?}"
            );
        }
        assert!(relative(Path::new(".github/workflows/ci.yml")).is_ok());
        assert!(relative(Path::new(".gitignore")).is_ok());
    }

    #[test]
    fn template_name_must_be_one_component() {
        assert!(template_name("go-service").is_ok());
        for bad in ["", ".", "..", "a/b", "../../x", "/abs"] {
            assert!(template_name(bad).is_err(), "accepted name: {bad:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_ancestor() {
        let root = std::env::temp_dir().join("tekton-safe-path-symlink");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();

        assert!(ensure_no_symlink(&root, Path::new("real/file")).is_ok());
        assert!(ensure_no_symlink(&root, Path::new("link/file")).is_err());
        assert!(ensure_no_symlink(&root, Path::new("missing/file")).is_ok());

        std::fs::remove_dir_all(&root).unwrap();
    }
}
