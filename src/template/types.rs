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

/// `url` without embedded secrets, for storing in project.toml (which is
/// committed) and for messages. Passwords are always removed; a user name is
/// removed only for http(s), where it is usually a token, and kept for ssh,
/// where it names the account (`ssh://git@host/repo`). Non-URL forms such as
/// `git@host:org/repo` carry no secret and are returned unchanged.
pub fn without_credentials(url: &str) -> String {
    let (prefix, rest) = match url.strip_prefix(GIT_SOURCE_PREFIX) {
        Some(rest) => (GIT_SOURCE_PREFIX, rest),
        None => ("", url),
    };
    match url::Url::parse(rest) {
        Ok(mut parsed) => {
            let is_http = matches!(parsed.scheme(), "http" | "https");
            let has_user_secret = is_http && !parsed.username().is_empty();
            if parsed.password().is_none() && !has_user_secret {
                return url.to_string();
            }
            // Both setters only fail for URLs that cannot have credentials at all.
            let _ = parsed.set_password(None);
            if is_http {
                let _ = parsed.set_username("");
            }
            format!("{prefix}{parsed}")
        }
        _ => url.to_string(),
    }
}

#[cfg(test)]
mod credential_tests {
    use super::without_credentials;

    #[test]
    fn strips_user_and_password_and_keeps_the_rest() {
        assert_eq!(
            without_credentials("git+https://bot:ghp_secret@github.com/org/repo"),
            "git+https://github.com/org/repo"
        );
        assert_eq!(
            without_credentials("https://token@github.com/org/repo"),
            "https://github.com/org/repo"
        );
    }

    #[test]
    fn keeps_ssh_user_but_drops_its_password() {
        assert_eq!(
            without_credentials("ssh://git:secret@github.com/org/repo.git"),
            "ssh://git@github.com/org/repo.git"
        );
    }

    #[test]
    fn leaves_urls_without_credentials_alone() {
        for url in [
            "git+https://github.com/org/repo",
            "git@github.com:org/repo.git",
            "git+ssh://git@github.com/org/repo.git",
        ] {
            assert_eq!(without_credentials(url), url);
        }
    }
}
