use anyhow::Result;
use owo_colors::OwoColorize;

use crate::auth;
use crate::cli::ListArgs;
use crate::config::Config;
use crate::registry::{TemplateEntry, cache, fetch, merge, version_cache};
use crate::template::{GitSource, source::fetch_versions_with_dates};

enum SourceKind {
    Local,
    Remote,
    Registry,
}

struct DisplayEntry {
    name: String,
    version: String,
    description: String,
    source: String,
    source_kind: SourceKind,
}

pub fn run(args: &ListArgs, config: &Config) -> Result<()> {
    let auth_env = auth::auth_env();
    let netrc_path = config.netrc_path.as_deref();

    let registry_templates = merge::merge(
        config
            .registries
            .iter()
            .filter_map(|r| {
                load_one(
                    &r.url,
                    args.cached,
                    config.cache_ttl_seconds,
                    &auth_env,
                    netrc_path,
                )
            })
            .collect(),
    );

    let mut entries: Vec<DisplayEntry> = config
        .templates
        .iter()
        .map(|t| DisplayEntry {
            name: t.name.clone(),
            version: resolve_inline_version(&t.name, &t.source, args.cached),
            description: t.description.clone(),
            source: t.source.clone(),
            source_kind: classify_source(&t.source),
        })
        .collect();

    entries.extend(registry_templates.iter().map(registry_entry_to_display));

    if entries.is_empty() {
        println!("No templates available.");
        return Ok(());
    }

    print_table(&entries, args.extended);
    Ok(())
}

fn registry_entry_to_display(t: &TemplateEntry) -> DisplayEntry {
    DisplayEntry {
        name: t.name.clone(),
        version: t.latest_version.clone(),
        description: t.description.clone(),
        source: t.source.clone(),
        source_kind: SourceKind::Registry,
    }
}

fn classify_source(source: &str) -> SourceKind {
    match GitSource::parse(source) {
        Some(s) if s.repo_url.starts_with("file://") => SourceKind::Local,
        Some(_) => SourceKind::Remote,
        None => SourceKind::Local,
    }
}

fn load_one(
    url: &str,
    cached: bool,
    ttl: u64,
    auth_env: &auth::AuthEnv,
    netrc_path: Option<&str>,
) -> Option<crate::registry::Registry> {
    if cached {
        return cache::load(url, ttl);
    }

    match fetch::fetch(url, auth_env, netrc_path) {
        Ok(registry) => {
            let _ = cache::save(url, &registry);
            Some(registry)
        }
        Err(e) => {
            eprintln!(
                "{} failed to fetch registry {url}: {e}",
                "!".yellow().bold()
            );
            cache::load(url, ttl)
        }
    }
}

fn resolve_inline_version(name: &str, source: &str, cached: bool) -> String {
    if !cached {
        if let Some(git_source) = GitSource::parse(source) {
            if let Ok(entries) = fetch_versions_with_dates(&git_source, name) {
                let _ = version_cache::save(name, &entries);
            }
        }
    }

    version_cache::latest_version(name).unwrap_or_else(|| "-".to_string())
}

fn print_table(entries: &[DisplayEntry], extended: bool) {
    let name_w = entries
        .iter()
        .map(|e| e.name.len())
        .max()
        .unwrap_or(4)
        .max(4);
    let source_w = entries
        .iter()
        .map(|e| e.source.len())
        .max()
        .unwrap_or(6)
        .max(6);

    if extended {
        println!(
            "{:<name_w$}  {:<8}  {:<9}  {:<source_w$}  {}",
            "NAME".bold(),
            "VERSION".bold(),
            "KIND".bold(),
            "SOURCE".bold(),
            "DESCRIPTION".bold(),
        );
    } else {
        println!(
            "{:<name_w$}  {:<8}  {:<9}  {}",
            "NAME".bold(),
            "VERSION".bold(),
            "KIND".bold(),
            "DESCRIPTION".bold(),
        );
    }

    for e in entries {
        let kind_label = match e.source_kind {
            SourceKind::Local => "[local]  ".yellow().to_string(),
            SourceKind::Remote => "[remote] ".dimmed().to_string(),
            SourceKind::Registry => "[remote] ".dimmed().to_string(),
        };
        if extended {
            println!(
                "{:<name_w$}  {:<8}  {}  {:<source_w$}  {}",
                e.name.cyan(),
                e.version,
                kind_label,
                e.source.dimmed(),
                e.description,
            );
        } else {
            println!(
                "{:<name_w$}  {:<8}  {}  {}",
                e.name.cyan(),
                e.version,
                kind_label,
                e.description,
            );
        }
    }
}
