use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::constants::{GIT_SOURCE_PREFIX, TEMPLATE_TOML};

#[derive(Debug, Deserialize, Clone)]
pub struct TemplateMeta {
    pub name: String,
    #[serde(default)]
    pub platform_files: Vec<String>,
    #[serde(default)]
    pub template_mode: TemplateMode,
    #[serde(default)]
    pub variables: Vec<Variable>,
}

impl TemplateMeta {
    /// Reads `template.toml` from the root of a template version.
    pub fn load(template_dir: &Path) -> Result<Self> {
        let path = template_dir.join(TEMPLATE_TOML);
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("template.toml not found: {}", path.display()))?;
        toml::from_str(&content)
            .with_context(|| format!("invalid template.toml: {}", path.display()))
    }
}

#[derive(Debug, Deserialize, Clone, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TemplateMode {
    #[default]
    Extension,
    All,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Variable {
    pub name: String,
    pub description: String,
    pub default: Option<String>,
    /// Fixed list of allowed values — renders as a select prompt.
    #[serde(default)]
    pub choices: Vec<String>,
    /// Regex pattern the input must match.
    pub validate: Option<String>,
    /// Error message shown when validation fails.
    pub validate_message: Option<String>,
}

/// Parsed git source URL: `git+<repo>`
#[derive(Debug, Clone)]
pub struct GitSource {
    pub repo_url: String,
}

impl GitSource {
    pub fn parse(raw: &str) -> Option<Self> {
        let normalized = if raw.starts_with(GIT_SOURCE_PREFIX) {
            raw.to_string()
        } else if raw.starts_with("https://") || raw.starts_with("git@") {
            format!("{GIT_SOURCE_PREFIX}{raw}")
        } else {
            return None;
        };
        let rest = normalized.strip_prefix(GIT_SOURCE_PREFIX)?;
        // strip any query string — monorepo paths no longer supported
        let repo_url = rest.split_once('?').map(|(u, _)| u).unwrap_or(rest);
        Some(GitSource {
            repo_url: repo_url.to_string(),
        })
    }
}

/// Resolved template source — either a remote git repo or a local directory.
#[derive(Debug, Clone)]
pub enum Source {
    Git(GitSource),
    Local(PathBuf),
}

impl Source {
    pub fn parse(raw: &str) -> Option<Self> {
        if let Some(git) = GitSource::parse(raw) {
            return Some(Source::Git(git));
        }
        let p = Path::new(raw);
        if p.is_absolute() || raw.starts_with("./") || raw.starts_with("../") {
            return Some(Source::Local(p.to_path_buf()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_source_url() {
        let s = GitSource::parse("git+https://github.com/company/go-service.git").unwrap();
        assert_eq!(s.repo_url, "https://github.com/company/go-service.git");
    }

    #[test]
    fn strips_query_string() {
        let s = GitSource::parse("git+https://github.com/company/templates.git?path=go-service")
            .unwrap();
        assert_eq!(s.repo_url, "https://github.com/company/templates.git");
    }

    #[test]
    fn returns_none_for_non_git_url() {
        assert!(GitSource::parse("ftp://example.com/repo.git").is_none());
        assert!(GitSource::parse("just-a-name").is_none());
    }

    #[test]
    fn normalizes_plain_https_url() {
        let s = GitSource::parse("https://github.com/org/repo.git").unwrap();
        assert_eq!(s.repo_url, "https://github.com/org/repo.git");
    }

    #[test]
    fn normalizes_git_at_url() {
        let s = GitSource::parse("git@github.com:org/repo.git").unwrap();
        assert_eq!(s.repo_url, "git@github.com:org/repo.git");
    }
}
