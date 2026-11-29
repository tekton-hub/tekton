use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use semver::Version;

use super::types::GitSource;
use crate::constants::{
    APP_NAME, CACHE_TEMPLATES_DIR, ENV_GIT_TERMINAL_PROMPT, GIT_CLONE_DEPTH,
    GIT_TAG_PEELING_SUFFIX, xdg_cache_dir,
};
use crate::registry::version_cache::VersionEntry;

pub fn available_versions(source: &GitSource) -> Result<Vec<Version>> {
    crate::output::progress("Checking versions ...");
    let stdout = git_ls_remote_tags(&source.repo_url)?;
    let versions = parse_plain_tags(&stdout);
    crate::output::progress_done(&format!(
        "\r✓ Found {} version{}   ",
        versions.len(),
        if versions.len() == 1 { "" } else { "s" }
    ));
    Ok(versions)
}

pub fn fetch_versions_with_dates(
    source: &GitSource,
    cache_name: &str,
) -> Result<Vec<VersionEntry>> {
    let bare_dir = bare_clone_dir(cache_name);
    if bare_dir.exists() {
        std::fs::remove_dir_all(&bare_dir).ok();
    }

    crate::output::progress(&format!("Fetching version history for {cache_name} ..."));
    let status = Command::new("git")
        .args([
            "clone",
            "--bare",
            &source.repo_url,
            bare_dir.to_str().unwrap_or_default(),
        ])
        .env(ENV_GIT_TERMINAL_PROMPT, "0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("failed to run git clone --bare")?;

    if !status.success() {
        bail!("git clone --bare failed for '{}'", source.repo_url);
    }
    crate::output::progress_done(&format!("\r✓ Fetched version history for {cache_name}   "));

    let refs_output = Command::new("git")
        .args([
            "-C",
            bare_dir.to_str().unwrap_or_default(),
            "for-each-ref",
            "--format=%(refname:short) %(creatordate:short)",
            "refs/tags/",
        ])
        .output()
        .context("failed to run git for-each-ref")?;

    std::fs::remove_dir_all(&bare_dir).ok();

    let stdout = String::from_utf8_lossy(&refs_output.stdout);
    Ok(parse_entries_with_dates(&stdout))
}

pub fn fetch_version(
    source: &GitSource,
    template_name: &str,
    version: &Version,
) -> Result<PathBuf> {
    let cache = cached_path(template_name, version);

    if cache.exists() {
        return Ok(cache);
    }

    crate::output::progress(&format!("Fetching {template_name} {version} ..."));
    let tmp = tempdir(template_name, version);
    clone_at_tag(&source.repo_url, version, &tmp)?;
    crate::output::progress_done(&format!("\r✓ Fetched {template_name} {version}   "));

    std::fs::create_dir_all(cache.parent().unwrap())
        .context("failed to create template cache directory")?;

    // Use rename; if it fails because another process already populated the cache, use that.
    if let Err(e) = std::fs::rename(&tmp, &cache) {
        std::fs::remove_dir_all(&tmp).ok();
        if !cache.exists() {
            return Err(e)
                .with_context(|| format!("failed to move template to cache: {}", cache.display()));
        }
    }

    Ok(cache)
}

fn parse_entries_with_dates(stdout: &str) -> Vec<VersionEntry> {
    let mut entries: Vec<(Version, String)> = stdout
        .lines()
        .filter_map(|line| {
            let (tag, date) = line.split_once(' ')?;
            let tag = tag.strip_suffix(GIT_TAG_PEELING_SUFFIX).unwrap_or(tag);
            let ver_str = tag.strip_prefix('v').unwrap_or(tag);
            let version = Version::parse(ver_str).ok()?;
            Some((version, date.to_string()))
        })
        .collect();

    entries.sort_by(|(a, _), (b, _)| a.cmp(b));
    entries.dedup_by(|(a, _), (b, _)| a == b);

    entries
        .into_iter()
        .map(|(v, date)| VersionEntry {
            version: v.to_string(),
            date,
        })
        .collect()
}

fn git_ls_remote_tags(repo_url: &str) -> Result<String> {
    let output = Command::new("git")
        .args(["ls-remote", "--tags", repo_url])
        .env(ENV_GIT_TERMINAL_PROMPT, "0")
        .output()
        .context("failed to run git ls-remote")?;

    if !output.status.success() {
        bail!(
            "git ls-remote failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_plain_tags(stdout: &str) -> Vec<Version> {
    let mut versions: Vec<Version> = stdout
        .lines()
        .filter_map(|line| {
            let tag = line.split('\t').nth(1)?;
            let tag = tag.strip_prefix("refs/tags/")?;
            let tag = tag.strip_suffix(GIT_TAG_PEELING_SUFFIX).unwrap_or(tag);
            let tag = tag.strip_prefix('v').unwrap_or(tag);
            Version::parse(tag).ok()
        })
        .collect();
    versions.sort();
    versions.dedup();
    versions
}

fn clone_at_tag(repo_url: &str, version: &Version, dest: &Path) -> Result<()> {
    let plain = version.to_string();
    let v_prefixed = format!("v{version}");

    for tag in [plain.as_str(), v_prefixed.as_str()] {
        if dest.exists() {
            std::fs::remove_dir_all(dest).ok();
        }
        if try_clone(repo_url, tag, dest).is_ok() {
            return Ok(());
        }
    }

    bail!("git clone failed: no matching tag for version {version} in '{repo_url}'");
}

fn try_clone(repo_url: &str, tag: &str, dest: &Path) -> Result<()> {
    let status = Command::new("git")
        .args([
            "clone",
            "--depth",
            GIT_CLONE_DEPTH,
            "--branch",
            tag,
            repo_url,
            dest.to_str().unwrap_or_default(),
        ])
        .env(ENV_GIT_TERMINAL_PROMPT, "0")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("failed to run git clone")?;

    if !status.success() {
        bail!("git clone failed for tag '{tag}'");
    }

    Ok(())
}

fn cached_path(template_name: &str, version: &Version) -> PathBuf {
    xdg_cache_dir()
        .join(APP_NAME)
        .join(CACHE_TEMPLATES_DIR)
        .join(template_name)
        .join(version.to_string())
}

fn bare_clone_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{APP_NAME}-bare-{name}"))
}

fn tempdir(template_name: &str, version: &Version) -> PathBuf {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let pid = std::process::id();
    std::env::temp_dir().join(format!(
        "{APP_NAME}-{template_name}-{version}-{pid}-{nonce}"
    ))
}
