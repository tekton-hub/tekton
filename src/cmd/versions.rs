use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use semver::Version;

use crate::auth;
use crate::cli::VersionsArgs;
use crate::config::Config;
use crate::registry::{cache, fetch, merge, version_cache};
use crate::template::cache as template_cache;
use crate::template::{GitSource, source::fetch_versions_with_dates};

pub fn run(args: &VersionsArgs, config: &Config) -> Result<()> {
    let source_url = resolve_source(args, config)?;
    let git_source = GitSource::parse(&source_url)
        .with_context(|| format!("invalid source URL: {source_url}"))?;

    let cache_name = args
        .template
        .clone()
        // Without a name, key the version cache by the source so two `--source`
        // lookups never read each other's versions.
        .unwrap_or_else(|| {
            format!(
                "_source-{}",
                template_cache::source_key(&git_source.repo_url)
            )
        });

    let entries = if args.cached {
        version_cache::load(&cache_name).unwrap_or_default()
    } else {
        let fetched = fetch_versions_with_dates(&git_source, &cache_name)?;
        let _ = version_cache::save(&cache_name, &fetched);
        fetched
    };

    if entries.is_empty() {
        println!("No versions found.");
        return Ok(());
    }

    let latest = entries
        .iter()
        .filter_map(|e| Version::parse(&e.version).ok())
        .filter(|v| v.pre.is_empty())
        .max()
        .map(|v| v.to_string());

    println!("{:<12}  {}", "VERSION".bold(), "DATE".bold());

    for entry in entries.iter().rev() {
        let is_latest = latest.as_deref() == Some(&entry.version);
        let version_col = if is_latest {
            format!("{:<12}", entry.version).cyan().bold().to_string()
        } else {
            format!("{:<12}", entry.version).to_string()
        };
        let marker = if is_latest { "  ← latest" } else { "" };
        println!("{}  {}{}", version_col, entry.date, marker.dimmed());
    }

    Ok(())
}

fn resolve_source(args: &VersionsArgs, config: &Config) -> Result<String> {
    if let Some(src) = &args.source {
        return Ok(src.clone());
    }

    let name = args
        .template
        .as_deref()
        .context("template name required when --source is not specified")?;

    if let Some(t) = config.templates.iter().find(|t| t.name == name) {
        return Ok(t.source.clone());
    }

    let auth_env = auth::auth_env();
    let netrc_path = config.netrc_path.as_deref();

    let registries: Vec<_> = config
        .registries
        .iter()
        .filter_map(|r| {
            cache::load(&r.url, config.cache_ttl_seconds)
                .or_else(|| fetch::fetch_or_warn(&r.url, &auth_env, netrc_path))
        })
        .collect();

    merge::merge(registries)
        .into_iter()
        .find(|t| t.name == name)
        .map(|t| t.source)
        .with_context(|| format!("template '{name}' not found"))
}
