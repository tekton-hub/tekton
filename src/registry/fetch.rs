use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use url::Url;

use crate::auth;

use super::types::Registry;

pub fn fetch(url: &str, auth_env: &auth::AuthEnv, netrc_path: Option<&str>) -> Result<Registry> {
    let content = download(url, auth_env, netrc_path)
        .with_context(|| format!("failed to fetch registry: {url}"))?;

    toml::from_str(&content).with_context(|| format!("invalid registry format: {url}"))
}

/// Like [`fetch`], but a failing registry is reported as a warning and skipped,
/// so one broken registry does not hide the templates of the others.
pub fn fetch_or_warn(
    url: &str,
    auth_env: &auth::AuthEnv,
    netrc_path: Option<&str>,
) -> Option<Registry> {
    fetch(url, auth_env, netrc_path)
        .map_err(|e| crate::output::warning(&format!("{e:#}")))
        .ok()
}

fn download(url: &str, auth_env: &auth::AuthEnv, netrc_path: Option<&str>) -> Result<String> {
    let mut request = ureq::get(url);

    if !is_https(url) {
        if auth_env.token.is_some() || credential_for(url, auth_env, netrc_path).is_some() {
            crate::output::warning(&format!(
                "not sending credentials to {url}: registry authentication requires https"
            ));
        }
    } else if let Some(token) = &auth_env.token {
        request = request.header("Authorization", &format!("Bearer {token}"));
    } else if let Some(cred) = credential_for(url, auth_env, netrc_path) {
        let encoded = base64_basic(&cred.login, &cred.password);
        request = request.header("Authorization", &format!("Basic {encoded}"));
    }

    let response = request.call().context("HTTP request failed")?;
    response
        .into_body()
        .read_to_string()
        .context("failed to read response body")
}

fn credential_for(
    url: &str,
    auth_env: &auth::AuthEnv,
    config_netrc: Option<&str>,
) -> Option<auth::Credential> {
    let hostname = hostname_from_url(url)?;
    let netrc_path = auth_env.netrc_path.as_deref().or(config_netrc);
    auth::find_netrc_credential(&hostname, netrc_path)
}

fn hostname_from_url(raw: &str) -> Option<String> {
    Url::parse(raw).ok()?.host_str().map(str::to_string)
}

fn base64_basic(login: &str, password: &str) -> String {
    STANDARD.encode(format!("{login}:{password}"))
}

fn is_https(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| url.scheme() == "https")
}
