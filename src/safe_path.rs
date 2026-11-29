//! Confinement of template-controlled paths to their root directory.
//!
//! Templates are fetched from remote repositories and are not trusted: a
//! `platform_files` entry, a rendered dynamic path, or a symlink must never let
//! tekton read or write outside the project or template it operates on.

use std::path::{Component, Path};

use anyhow::{Result, bail};

/// Accepts a path only if it is non-empty and made of plain names — no `..`,
/// `.`, root, or prefix components — so joining it onto a root stays inside.
pub fn relative(path: &Path) -> Result<&Path> {
    let plain = path
        .components()
        .all(|component| matches!(component, Component::Normal(_)));
    if path.as_os_str().is_empty() || !plain {
        bail!(
            "unsafe path '{}': template paths must be relative and must not contain '..'",
            path.display()
        );
    }
    Ok(path)
}

/// Fails if `root/relative`, or any directory between `root` and it, is a
/// symlink, so a write through that path cannot be redirected outside `root`.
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
    fn accepts_plain_relative_paths() {
        assert!(relative(Path::new("Makefile")).is_ok());
        assert!(relative(Path::new(".github/workflows/ci.yml")).is_ok());
    }

    #[test]
    fn rejects_paths_that_leave_the_root() {
        for unsafe_path in ["", "../x", "a/../../x", "x/..", "/etc/passwd", "./x"] {
            assert!(
                relative(Path::new(unsafe_path)).is_err(),
                "accepted unsafe path: {unsafe_path:?}"
            );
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
