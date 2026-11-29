use std::env;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use semver::Version;

use crate::constants::LOCAL_VERSION;
use crate::project;
use crate::template::{GitSource, source, versions};

pub fn run() -> Result<()> {
    let project_dir = env::current_dir().context("failed to get current directory")?;
    let project_config = project::load(&project_dir)?;

    let tekton = &project_config.tekton;

    println!(
        "{:<10} {}",
        "Template:".dimmed(),
        tekton.template.cyan().bold()
    );
    println!("{:<10} {}", "Source:".dimmed(), tekton.source.dimmed());

    if tekton.version == LOCAL_VERSION {
        println!("{:<10} {}", "Version:".dimmed(), LOCAL_VERSION.yellow());
        return Ok(());
    }

    let current = Version::parse(&tekton.version)
        .with_context(|| format!("invalid version in project.toml: {}", tekton.version))?;

    let latest = GitSource::parse(&tekton.source)
        .and_then(|git| source::available_versions(&git).ok())
        .and_then(|all| versions::latest_stable(&all).cloned());

    match latest {
        Some(ref latest) if latest > &current => {
            println!(
                "{:<10} {}  →  {} available",
                "Version:".dimmed(),
                current.to_string().yellow(),
                latest.to_string().green().bold(),
            );
        }
        Some(_) => {
            println!(
                "{:<10} {}  {}",
                "Version:".dimmed(),
                current.to_string().green(),
                "(up to date)".dimmed(),
            );
        }
        None => {
            println!("{:<10} {}", "Version:".dimmed(), current);
        }
    }

    Ok(())
}
