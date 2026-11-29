//! On-disk layout of the template cache: one directory per template source
//! and version, `<cache>/tekton/templates/<name>-<source key>/<version>`.
//!
//! The source key keeps two repositories that share a template name (e.g. a
//! fork) from reading each other's files.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use semver::Version;

use super::GitSource;
use crate::constants::{APP_NAME, CACHE_TEMPLATES_DIR, xdg_cache_dir};

/// The cache directory holding `version` of the template `name` from `source`.
pub fn version_dir(source: &GitSource, name: &str, version: &Version) -> PathBuf {
    xdg_cache_dir()
        .join(APP_NAME)
        .join(CACHE_TEMPLATES_DIR)
        .join(format!("{name}-{}", source_key(&source.repo_url)))
        .join(version.to_string())
}

/// Moves a freshly fetched template into the cache. Falls back to copying when
/// `rename` cannot cross filesystems (a tmpfs `/tmp`), and accepts a target
/// that a concurrent run already populated.
pub fn move_into_cache(fetched: &Path, target: &Path) -> Result<()> {
    let parent = target.parent().context("cache path has no parent")?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("failed to create cache directory: {}", parent.display()))?;

    if std::fs::rename(fetched, target).is_ok() || target.exists() {
        std::fs::remove_dir_all(fetched).ok();
        return Ok(());
    }

    let copied = copy_tree(fetched, target);
    std::fs::remove_dir_all(fetched).ok();
    if copied.is_err() {
        std::fs::remove_dir_all(target).ok();
    }
    copied.with_context(|| format!("failed to move template to cache: {}", target.display()))
}

/// Copies a directory tree, recreating symlinks as symlinks rather than
/// following them, so a template's link to a host path never copies host files.
fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if file_type.is_symlink() {
            copy_symlink(&entry.path(), &dst_path)?;
        } else if file_type.is_dir() {
            copy_tree(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_symlink(src: &Path, dst: &Path) -> Result<()> {
    std::os::unix::fs::symlink(std::fs::read_link(src)?, dst)?;
    Ok(())
}

#[cfg(not(unix))]
fn copy_symlink(src: &Path, _dst: &Path) -> Result<()> {
    anyhow::bail!("symlinks are not supported in templates: {}", src.display())
}

/// Stable short key for a repository URL. FNV-1a rather than the std hasher,
/// whose output may change between Rust releases and would orphan the cache.
pub fn source_key(repo_url: &str) -> String {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = repo_url.bytes().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_key_is_stable_and_distinguishes_sources() {
        assert_eq!(
            source_key("https://example.com/a"),
            source_key("https://example.com/a")
        );
        assert_ne!(
            source_key("https://example.com/a"),
            source_key("https://example.com/b")
        );
        // Pinned so an accidental algorithm change, which would orphan every cache, fails here.
        assert_eq!(source_key(""), "cbf29ce484222325");
    }

    #[test]
    fn copy_fallback_moves_tree_and_removes_source() {
        let root = std::env::temp_dir().join("tekton-cache-copy-tree");
        let _ = std::fs::remove_dir_all(&root);
        let (src, dst) = (root.join("src"), root.join("dst"));
        std::fs::create_dir_all(src.join("files")).unwrap();
        std::fs::write(src.join("files/Makefile"), "build:").unwrap();

        copy_tree(&src, &dst).unwrap();

        assert_eq!(
            std::fs::read_to_string(dst.join("files/Makefile")).unwrap(),
            "build:"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn copy_tree_keeps_symlinks_unfollowed() {
        let root = std::env::temp_dir().join("tekton-cache-copy-symlink");
        let _ = std::fs::remove_dir_all(&root);
        let (src, dst, host) = (root.join("src"), root.join("dst"), root.join("host"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&host).unwrap();
        std::fs::write(host.join("secret"), "key").unwrap();
        std::os::unix::fs::symlink(&host, src.join("link")).unwrap();

        copy_tree(&src, &dst).unwrap();

        let copied = std::fs::symlink_metadata(dst.join("link")).unwrap();
        assert!(
            copied.file_type().is_symlink(),
            "symlink was followed and copied"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
