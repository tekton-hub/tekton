use std::env;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use semver::Version;

use crate::constants::LOCAL_VERSION;
use crate::diff::{FileStatus, display};
use crate::output;
use crate::project;
use crate::prompt;
use crate::template::{GitSource, TemplateMeta, cache, source, versions};
use crate::update::{PlanInputs, UpdatePlan, build_plan};

/// Exit codes of `tekton diff`.
pub const EXIT_UP_TO_DATE: i32 = 0;
pub const EXIT_UPDATE_AVAILABLE: i32 = 1;
pub const EXIT_ERROR: i32 = 2;

pub fn run() -> Result<i32> {
    let project_dir = env::current_dir().context("failed to get current directory")?;
    let project_config = project::load(&project_dir)?;

    if project_config.tekton.version == LOCAL_VERSION {
        output::warning(
            "this project was initialized from a local template — there is nothing to diff against",
        );
        return Ok(EXIT_UP_TO_DATE);
    }

    let source_url = GitSource::parse(&project_config.tekton.source)
        .with_context(|| format!("invalid source: {}", project_config.tekton.source))?;

    let current = Version::parse(&project_config.tekton.version)
        .with_context(|| format!("invalid version: {}", project_config.tekton.version))?;

    let template_name = &project_config.tekton.template;
    let versions = source::available_versions(&source_url)?;

    let latest = match versions::default_target(&versions, &current) {
        Some(v) => v,
        None => {
            output::warning("no stable versions found");
            return Ok(EXIT_ERROR);
        }
    };

    if current >= latest {
        output::success("already up to date");
        return Ok(EXIT_UP_TO_DATE);
    }

    let steps = versions::update_steps(&versions, &current, &latest);

    // The current version is the 3-way base; it may be missing from a cold cache.
    source::fetch_version(&source_url, template_name, &current)?;
    for version in &steps {
        source::fetch_version(&source_url, template_name, version)?;
    }

    let meta = TemplateMeta::load(&cache::version_dir(&source_url, template_name, &latest))?;

    // Same variables `update` would use, so the preview matches the update.
    let vars = prompt::collect_variables(&meta.variables, &project_config.vars, false)
        .unwrap_or_else(|e| {
            output::warning(&format!("{e:#}; previewing without it"));
            project_config.vars.clone()
        });
    let inputs = PlanInputs {
        template_name,
        project_dir: &project_dir,
        source: &source_url,
        start_version: &current,
        start_vars: &project_config.vars,
        vars: &vars,
    };
    let plan = build_plan(&inputs, &current, &latest, &steps)?;

    print_plan(&plan, true);

    Ok(EXIT_UPDATE_AVAILABLE)
}

pub fn print_plan(plan: &UpdatePlan, show_diff: bool) {
    println!(
        "\nTemplate: {}  {} → {}  ({} version{})\n",
        plan.template_name.bold(),
        plan.from_version.to_string().dimmed(),
        plan.to_version.to_string().cyan().bold(),
        plan.steps.len(),
        if plan.steps.len() == 1 { "" } else { "s" },
    );

    for step in &plan.steps {
        println!("{}", format!("Version {}", step.version).bold());

        for diff in &step.file_diffs {
            match diff.status {
                FileStatus::Updated => {
                    if show_diff {
                        println!();
                        display::print_unified(diff);
                    } else {
                        println!("  {} {}", "~".cyan(), diff.path);
                    }
                }
                FileStatus::Unchanged => {
                    if !show_diff {
                        println!("  {} {}", "=".dimmed(), diff.path.dimmed());
                    }
                }
                FileStatus::LocallyModified => {
                    if show_diff {
                        println!();
                        display::print_unified(diff);
                    } else {
                        println!(
                            "  {} {} {}",
                            "!".yellow().bold(),
                            diff.path,
                            "(locally modified)".yellow()
                        );
                    }
                }
            }
        }

        if step.has_migration {
            println!("  {} migration.md", "✎".yellow());
        }

        println!();
    }
}
