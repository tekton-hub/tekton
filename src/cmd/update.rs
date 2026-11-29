use std::env;
use std::io::IsTerminal;

use anyhow::{Context, Result, bail};
use semver::Version;

use crate::cli::UpdateArgs;
use crate::config::{Config, DirtyRepoBehavior};
use crate::constants::LOCAL_VERSION;
use crate::diff::FileStatus;
use crate::hooks;
use crate::output;
use crate::project;
use crate::prompt;
use crate::template::{GitSource, TemplateMeta, cache, source, versions};
use crate::update::plan::UpdateStep;
use crate::update::{ConflictPolicy, PlanInputs, apply_files, build_plan, build_step};

pub fn run(args: &UpdateArgs, config: &Config) -> Result<()> {
    let project_dir = env::current_dir().context("failed to get current directory")?;
    let project_config = project::load(&project_dir)?;

    if project_config.tekton.version == LOCAL_VERSION {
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
        versions::default_target(&versions, &current)
            .with_context(|| format!("no stable versions found for template '{template_name}'"))?
    };

    if current >= latest {
        output::success("already up to date");
        return Ok(());
    }

    let steps = versions::update_steps(&versions, &current, &latest);

    // The current version is the 3-way base; it may be missing from a cold cache.
    source::fetch_version(&source_url, template_name, &current)?;
    for version in &steps {
        source::fetch_version(&source_url, template_name, version)?;
    }

    let meta = TemplateMeta::load(&cache::version_dir(&source_url, template_name, &latest))?;

    // `--yes` promises an unattended run, so it never blocks on a prompt either.
    let interactive = !args.yes && std::io::stdin().is_terminal();
    let on_conflict = conflict_policy(args.on_conflict, interactive)?;

    // Collected before planning so the preview renders new variables too.
    // `--var` wins over the values saved in project.toml.
    prompt::warn_undeclared(&meta.variables, args.vars.iter().map(|(key, _)| key));
    let mut overrides = project_config.vars.clone();
    overrides.extend(args.vars.iter().cloned());
    let vars = prompt::collect_variables(&meta.variables, &overrides, interactive)?;
    let inputs = PlanInputs {
        template_name,
        project_dir: &project_dir,
        source: &source_url,
        start_version: &current,
        start_vars: &project_config.vars,
        vars: &vars,
    };
    let plan = build_plan(&inputs, &current, &latest, &steps)?;

    if args.dry_run {
        crate::cmd::diff::print_plan(&plan, true);
        return Ok(());
    }

    // Only a real update writes files, so a dry run is allowed on a dirty tree.
    check_dirty_repo(&project_dir, &config.on_dirty_repo)?;

    if !args.yes {
        if !interactive {
            bail!("no terminal to confirm the update; pass --yes to apply it non-interactively");
        }
        if !prompt::display_and_confirm(&plan)? {
            bail!("update cancelled");
        }
    }

    // Each step is re-planned against the files the previous step left behind,
    // and recorded in project.toml as soon as it is applied, so an interrupted
    // update leaves the project consistently at the last applied version.
    let hooks_enabled = config.hooks_enabled && !args.no_hooks;
    let mut previous = &current;
    for version in &steps {
        let step_dir = cache::version_dir(&source_url, template_name, version);

        // Refuse before the pre-update hook runs, so a refused step has no side
        // effects at all; the step is re-planned after the hook below.
        if on_conflict == ConflictPolicy::Fail {
            ensure_no_conflicts(&build_step(&inputs, previous, version)?, previous)?;
        }

        if hooks_enabled {
            hooks::run_all(
                &hooks::pre_update(&step_dir)?,
                &step_dir,
                &project_dir,
                &vars,
            )
            .with_context(|| {
                format!("pre-update hook for {version} failed; project left at {previous}")
            })?;
        }

        let step = build_step(&inputs, previous, version)?;
        if on_conflict == ConflictPolicy::Fail {
            ensure_no_conflicts(&step, previous)?;
        }
        apply_files(&step, &project_dir, on_conflict)?;
        project::update_vars(&project_dir, &vars)?;
        project::update_version(&project_dir, &version.to_string())?;

        output::show_migration(&step_dir);
        if hooks_enabled {
            hooks::run_all(
                &hooks::post_update(&step_dir)?,
                &step_dir,
                &project_dir,
                &vars,
            )
            .with_context(|| {
                format!("post-update hook failed; {version} files are already applied")
            })?;
        }
        previous = version;
    }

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

/// Under `--on-conflict=fail` (the default without a terminal) a locally
/// modified platform file refuses the step before any of its files are written.
fn ensure_no_conflicts(step: &UpdateStep, previous: &Version) -> Result<()> {
    let conflicts: Vec<&str> = step
        .file_diffs
        .iter()
        .filter(|diff| diff.status == FileStatus::LocallyModified)
        .map(|diff| diff.path.as_str())
        .collect();
    if conflicts.is_empty() {
        return Ok(());
    }
    bail!(
        "cannot apply {}: locally modified platform files: {}. Project left at {previous}; \
         run `tekton update` in a terminal, or pass --on-conflict=skip|theirs",
        step.version,
        conflicts.join(", ")
    )
}

/// `--on-conflict` if given, else ask when a terminal is attached and fail
/// otherwise; asking without a terminal is refused up front.
fn conflict_policy(requested: Option<ConflictPolicy>, interactive: bool) -> Result<ConflictPolicy> {
    match requested {
        Some(ConflictPolicy::Ask) if !interactive => {
            bail!("--on-conflict=ask needs a terminal; use fail, skip or theirs with --yes")
        }
        Some(policy) => Ok(policy),
        None if interactive => Ok(ConflictPolicy::Ask),
        None => Ok(ConflictPolicy::Fail),
    }
}
