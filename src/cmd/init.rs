use std::io::IsTerminal;
use std::path::Path;

use anyhow::{Context, Result};
use semver::Version;

use crate::auth;
use crate::cli::InitArgs;
use crate::config::Config;
use crate::constants::TEMPLATE_TOML;
use crate::hooks;
use crate::output;
use crate::project;
use crate::prompt;
use crate::registry::{cache, fetch, merge};
use crate::safe_path;
use crate::template::{self, GitSource, Source, TemplateMeta, copy, render};

pub fn run(args: &InitArgs, config: &Config) -> Result<()> {
    // When --source is given, a single positional arg is the target directory, not a template
    // name. Detect this by checking whether the positional looks like a path.
    let (directory, name_override) = resolve_directory_and_name(args);
    let directory = directory.as_path();

    let source_url = resolve_source(args, config)?;
    let source =
        Source::parse(&source_url).with_context(|| format!("invalid source: {source_url}"))?;

    let (final_dir, meta, template_name, version) = match source {
        Source::Local(ref path) => {
            let path = path
                .canonicalize()
                .with_context(|| format!("local template not found: {}", path.display()))?;
            let meta = load_meta(&path)?;
            let name = name_override.as_deref().unwrap_or(&meta.name).to_string();
            safe_path::template_name(&name)?;
            (path, meta, name, "local".to_string())
        }
        Source::Git(ref git_source) => {
            let version = resolve_version(git_source, args.version.as_deref())?;
            let template_dir = template::source::fetch_version(
                git_source,
                &temp_cache_name(git_source, &version),
                &version,
            )?;
            let meta = load_meta(&template_dir)?;
            let name = name_override.as_deref().unwrap_or(&meta.name).to_string();
            safe_path::template_name(&name)?;
            let final_dir = ensure_cached_under_name(&template_dir, &name, &version)?;
            (final_dir, meta, name, version.to_string())
        }
    };

    copy::prepare_destination(directory, args.force)?;

    if config.hooks_enabled && !args.no_hooks {
        let pre_hooks = hooks::pre_init(&final_dir)?;
        hooks::run_all(&pre_hooks, &final_dir, directory, &Default::default())?;
    }

    let overrides = args.vars_map();
    let vars =
        prompt::collect_variables(&meta.variables, &overrides, std::io::stdin().is_terminal())?;

    render::render_dir(&final_dir, directory, &vars, &meta.template_mode)?;

    let project_config = project::ProjectConfig {
        tekton: project::TektonSection {
            template: template_name.clone(),
            version: version.clone(),
            source: source_url.clone(),
        },
        vars: vars.clone(),
    };
    project::create(directory, &project_config)?;

    output::show_migration(&final_dir);

    if config.hooks_enabled && !args.no_hooks {
        let post_hooks = hooks::post_init(&final_dir)?;
        hooks::run_all(&post_hooks, &final_dir, directory, &vars)?;
    }

    output::success(&format!(
        "project '{}' created from {} {}",
        directory.display(),
        template_name,
        version,
    ));

    Ok(())
}

/// When `--source` is supplied and only one positional arg is given, clap puts it in `template`
/// instead of `directory`. If that arg looks like a filesystem path, treat it as the target
/// directory and return no name override.
fn resolve_directory_and_name(args: &InitArgs) -> (std::path::PathBuf, Option<String>) {
    let default_dir = std::path::PathBuf::from(".");

    if args.source.is_some()
        && args.directory.is_none()
        && let Some(t) = &args.template
        && (std::path::Path::new(t).is_absolute() || t.starts_with("./") || t.starts_with("../"))
    {
        return (std::path::PathBuf::from(t), None);
    }

    let dir = args.directory.clone().unwrap_or(default_dir);
    (dir, args.template.clone())
}

fn resolve_source(args: &InitArgs, config: &Config) -> Result<String> {
    if let Some(src) = &args.source {
        return Ok(src.clone());
    }

    let name = args
        .template
        .as_deref()
        .with_context(|| "template name required when --source is not specified")?;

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

    let templates = merge::merge(registries);

    templates
        .into_iter()
        .find(|t| t.name == name)
        .map(|t| t.source)
        .with_context(|| format!("template '{name}' not found in any registry"))
}

fn resolve_version(source: &GitSource, requested: Option<&str>) -> Result<Version> {
    let versions = template::source::available_versions(source)?;
    if let Some(v) = requested {
        let parsed = Version::parse(v).with_context(|| format!("invalid version: {v}"))?;
        versions
            .into_iter()
            .find(|ver| ver == &parsed)
            .with_context(|| format!("version {v} not found"))
    } else {
        versions
            .into_iter()
            .last()
            .context("no versions found for template")
    }
}

fn load_meta(template_dir: &Path) -> Result<TemplateMeta> {
    let path = template_dir.join(TEMPLATE_TOML);
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("template.toml not found in: {}", template_dir.display()))?;
    toml::from_str(&content).context("invalid template.toml")
}

/// When init is called without a name, we fetch under a temp name, then rename the cache
/// directory to the real name read from template.toml.
fn temp_cache_name(source: &GitSource, version: &Version) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.repo_url.hash(&mut hasher);
    let url_hash = hasher.finish();
    format!("_tmp_{version}_{url_hash:x}")
}

fn ensure_cached_under_name(
    current: &Path,
    name: &str,
    version: &Version,
) -> Result<std::path::PathBuf> {
    use crate::constants::{APP_NAME, CACHE_TEMPLATES_DIR, xdg_cache_dir};

    let target = xdg_cache_dir()
        .join(APP_NAME)
        .join(CACHE_TEMPLATES_DIR)
        .join(name)
        .join(version.to_string());

    if target == current {
        return Ok(target);
    }

    if !target.exists() {
        std::fs::create_dir_all(target.parent().unwrap())
            .context("failed to create cache directory")?;
        // try rename first (same filesystem), fall back to copy
        if std::fs::rename(current, &target).is_err() {
            copy_dir(current, &target)?;
            std::fs::remove_dir_all(current).ok();
        }
    } else {
        // already cached under real name — remove the temp entry
        std::fs::remove_dir_all(current).ok();
    }

    Ok(target)
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let dst_path = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}
