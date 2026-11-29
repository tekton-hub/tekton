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
    } else if let Some(token) = token_for(url, auth_env) {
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

/// `TEKTON_TOKEN`, unless `TEKTON_TOKEN_HOST` restricts it to another host.
fn token_for<'a>(url: &str, auth_env: &'a auth::AuthEnv) -> Option<&'a str> {
    let token = auth_env.token.as_deref()?;
    match &auth_env.token_host {
        Some(host) => {
            // URL hosts are lowercase and carry no port; accept either in the setting.
            let wanted = host
                .split(':')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            (hostname_from_url(url).as_deref() == Some(wanted.as_str())).then_some(token)
        }
        None => Some(token),
    }
}

/// A registry from the cache while it is fresh, otherwise fetched and cached
/// for the next run. A failing fetch is reported and skipped.
pub fn cached_or_fetch(
    url: &str,
    ttl_seconds: u64,
    auth_env: &auth::AuthEnv,
    netrc_path: Option<&str>,
) -> Option<Registry> {
    if let Some(registry) = super::cache::load(url, ttl_seconds) {
        return Some(registry);
    }
    let registry = fetch_or_warn(url, auth_env, netrc_path)?;
    if let Err(e) = super::cache::save(url, &registry) {
        crate::output::warning(&format!("failed to cache registry {url}: {e:#}"));
    }
    Some(registry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auth_env(token_host: Option<&str>) -> auth::AuthEnv {
        auth::AuthEnv {
            token: Some("secret".to_string()),
            token_host: token_host.map(str::to_string),
            netrc_path: None,
        }
    }

    #[test]
    fn token_goes_to_every_registry_without_token_host() {
        assert_eq!(
            token_for("https://any.example/r.toml", &auth_env(None)),
            Some("secret")
        );
    }

    #[test]
    fn token_host_restricts_the_token_to_one_host() {
        let env = auth_env(Some("registry.corp"));
        assert_eq!(
            token_for("https://registry.corp/r.toml", &env),
            Some("secret")
        );
        assert_eq!(token_for("https://public.example/r.toml", &env), None);
        let with_case_and_port = auth_env(Some("Registry.Corp:8443"));
        assert_eq!(
            token_for("https://registry.corp:8443/r.toml", &with_case_and_port),
            Some("secret")
        );
    }
}
