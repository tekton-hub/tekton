use std::env;
use std::path::PathBuf;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use semver::Version;

use crate::constants::{APP_NAME, CACHE_TEMPLATES_DIR, TEMPLATE_TOML, xdg_cache_dir};
use crate::diff::{FileStatus, display};
use crate::output;
use crate::project;
use crate::prompt;
use crate::template::{GitSource, source};
use crate::update::{PlanInputs, UpdatePlan, build_plan, versions_between};

pub fn run() -> Result<i32> {
    let project_dir = env::current_dir().context("failed to get current directory")?;
    let project_config = project::load(&project_dir)?;

    let source_url = GitSource::parse(&project_config.tekton.source)
        .with_context(|| format!("invalid source: {}", project_config.tekton.source))?;

    let current = Version::parse(&project_config.tekton.version)
        .with_context(|| format!("invalid version: {}", project_config.tekton.version))?;

    let template_name = &project_config.tekton.template;
    let versions = source::available_versions(&source_url)?;

    let latest = match versions.iter().last() {
        Some(v) => v.clone(),
        None => {
            output::warning("no versions found");
            return Ok(2);
        }
    };

    if current >= latest {
        output::success("already up to date");
        return Ok(0);
    }

    let steps = versions_between(&source_url, &current, &latest)?;

    // The current version is the 3-way base; it may be missing from a cold cache.
    source::fetch_version(&source_url, template_name, &current)?;
    for version in &steps {
        source::fetch_version(&source_url, template_name, version)?;
    }

    let cache_root = template_cache_root();
    let meta = load_meta(&cache_root, template_name, &latest)?;

    // Same variables `update` would use, so the preview matches the update.
    let vars = prompt::collect_variables(&meta.variables, &project_config.vars, false)
        .unwrap_or_else(|e| {
            output::warning(&format!("{e:#}; previewing without it"));
            project_config.vars.clone()
        });
    let inputs = PlanInputs {
        template_name,
        project_dir: &project_dir,
        template_cache_root: &cache_root,
        platform_files: &meta.platform_files,
        template_mode: &meta.template_mode,
        vars: &vars,
    };
    let plan = build_plan(&inputs, &current, &latest, &steps)?;

    print_plan(&plan, true);

    Ok(1)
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

fn template_cache_root() -> PathBuf {
    xdg_cache_dir().join(APP_NAME).join(CACHE_TEMPLATES_DIR)
}

fn load_meta(
    cache_root: &std::path::Path,
    template_name: &str,
    version: &Version,
) -> Result<crate::template::TemplateMeta> {
    let path = cache_root
        .join(template_name)
        .join(version.to_string())
        .join(TEMPLATE_TOML);
    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("template.toml not found: {}", path.display()))?;
    toml::from_str(&content).context("invalid template.toml")
}
