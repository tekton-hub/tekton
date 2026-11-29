use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use semver::Version;

use crate::cli::UpdateArgs;
use crate::config::{Config, DirtyRepoBehavior};
use crate::constants::{APP_NAME, CACHE_TEMPLATES_DIR, TEMPLATE_TOML, xdg_cache_dir};
use crate::output;
use crate::project;
use crate::prompt;
use crate::template::{GitSource, source};
use crate::update::{apply_step, build_plan, versions_between};

pub fn run(args: &UpdateArgs, config: &Config) -> Result<()> {
    let project_dir = env::current_dir().context("failed to get current directory")?;
    let project_config = project::load(&project_dir)?;

    check_dirty_repo(&project_dir, &config.on_dirty_repo)?;

    if project_config.tekton.version == "local" {
        output::warning(
            "this project was initialized from a local template — update is not available",
        );
        return Ok(());
    }

    let source_url = GitSource::parse(&project_config.tekton.source).with_context(|| {
        format!(
            "invalid source in project.toml: {}",
            project_config.tekton.source
        )
    })?;

    let current = Version::parse(&project_config.tekton.version).with_context(|| {
        format!(
            "invalid version in project.toml: {}",
            project_config.tekton.version
        )
    })?;

    let template_name = &project_config.tekton.template;
    let versions = source::available_versions(&source_url)?;

    let latest = if let Some(v) = &args.version {
        let parsed = Version::parse(v).with_context(|| format!("invalid --version: {v}"))?;
        versions
            .iter()
            .find(|ver| *ver == &parsed)
            .with_context(|| format!("version {v} not found for template '{template_name}'"))?
            .clone()
    } else {
        versions
            .iter()
            .last()
            .with_context(|| format!("no versions found for template '{template_name}'"))?
            .clone()
    };

    if current >= latest {
        output::success("already up to date");
        return Ok(());
    }

    let steps = versions_between(&source_url, &current, &latest)?;

    // The current version is the 3-way base; it may be missing from a cold cache.
    source::fetch_version(&source_url, template_name, &current)?;
    for version in &steps {
        source::fetch_version(&source_url, template_name, version)?;
    }

    let cache_root = template_cache_root();
    let meta = load_meta_for_version(&cache_root, template_name, &latest)?;

    let plan = build_plan(
        template_name,
        &current,
        &latest,
        &steps,
        &project_dir,
        &cache_root,
        &meta.platform_files,
        &project_config.vars,
    )?;

    if args.dry_run {
        crate::cmd::diff::print_plan(&plan, true);
        return Ok(());
    }

    if !args.yes && !prompt::display_and_confirm(&plan)? {
        bail!("update cancelled");
    }

    for step in &plan.steps {
        let step_dir = cache_root
            .join(template_name)
            .join(step.version.to_string());

        let new_vars = prompt::collect_variables(&meta.variables, &project_config.vars)?;

        apply_step(
            step,
            &step_dir,
            &project_dir,
            &new_vars,
            config.hooks_enabled && !args.no_hooks,
        )?;
        project::update_vars(&project_dir, &new_vars)?;
    }

    project::update_version(&project_dir, &latest.to_string())?;

    output::success(&format!(
        "updated {} from {} to {}",
        template_name, current, latest
    ));

    Ok(())
}

fn check_dirty_repo(project_dir: &std::path::Path, behavior: &DirtyRepoBehavior) -> Result<()> {
    if matches!(behavior, DirtyRepoBehavior::Ignore) {
        return Ok(());
    }

    let output = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(project_dir)
        .output();

    let is_dirty = output
        .ok()
        .filter(|o| o.status.success())
        .map(|o| !o.stdout.is_empty())
        .unwrap_or(false);

    if !is_dirty {
        return Ok(());
    }

    match behavior {
        DirtyRepoBehavior::Abort => bail!(
            "working directory has uncommitted changes. Commit or stash them before updating, \
             or set on_dirty_repo = \"warn\" in config."
        ),
        DirtyRepoBehavior::Warn => {
            output::warning("working directory has uncommitted changes — proceeding anyway");
            Ok(())
        }
        DirtyRepoBehavior::Ignore => Ok(()),
    }
}

fn template_cache_root() -> PathBuf {
    xdg_cache_dir().join(APP_NAME).join(CACHE_TEMPLATES_DIR)
}

fn load_meta_for_version(
    cache_root: &std::path::Path,
    template_name: &str,
    version: &Version,
) -> Result<crate::template::TemplateMeta> {
    let template_dir = cache_root.join(template_name).join(version.to_string());
    let path = template_dir.join(TEMPLATE_TOML);
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("template.toml not found: {}", path.display()))?;
    toml::from_str(&content).context("invalid template.toml")
}
