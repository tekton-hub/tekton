use std::collections::HashMap;
use std::path::PathBuf;

use clap::{Parser, Subcommand};

pub use crate::update::ConflictPolicy;

#[derive(Parser)]
#[command(
    name = "tekton",
    about = "Project scaffolding and template update tool"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
    /// Enable verbose output (show progress messages)
    #[arg(long, short = 'v', global = true)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Create a new project from a template
    Init(InitArgs),
    /// Apply template updates to the current project
    Update(UpdateArgs),
    /// Show what would change on the next update
    Diff,
    /// List available templates
    List(ListArgs),
    /// Show available versions of a template
    Versions(VersionsArgs),
    /// Extract a template from an existing project
    Extract(ExtractArgs),
    /// Show current template status and available updates
    Status,
    /// Manage tekton configuration
    Config(ConfigArgs),
}

#[derive(clap::Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub command: ConfigCommands,
}

#[derive(Subcommand)]
pub enum ConfigCommands {
    /// Create a default config file
    Init,
    /// Print the path to the config file
    Path,
}

#[derive(clap::Args)]
pub struct InitArgs {
    /// Template name (optional when --source is given; defaults to name in template.toml)
    pub template: Option<String>,
    /// Target directory (defaults to current directory)
    pub directory: Option<PathBuf>,
    /// Override template variables (key=value)
    #[arg(long = "var", value_parser = parse_var, action = clap::ArgAction::Append)]
    pub vars: Vec<(String, String)>,
    /// Skip hooks
    #[arg(long)]
    pub no_hooks: bool,
    /// Use a git source URL directly, bypassing the registry
    #[arg(long)]
    pub source: Option<String>,
    /// Initialize into a non-empty directory (platform files are overwritten, other files kept)
    #[arg(long)]
    pub force: bool,
    /// Use a specific template version instead of the latest
    #[arg(long)]
    pub version: Option<String>,
}

impl InitArgs {
    pub fn vars_map(&self) -> HashMap<String, String> {
        self.vars.iter().cloned().collect()
    }
}

#[derive(clap::Args)]
pub struct UpdateArgs {
    /// Skip hooks
    #[arg(long)]
    pub no_hooks: bool,
    /// Show what would change without applying
    #[arg(long)]
    pub dry_run: bool,
    /// Apply without interactive confirmation
    #[arg(long)]
    pub yes: bool,
    /// Update to a specific version instead of the latest
    #[arg(long)]
    pub version: Option<String>,
    /// Set template variables (key=value); saved to project.toml
    #[arg(long = "var", value_parser = parse_var, action = clap::ArgAction::Append)]
    pub vars: Vec<(String, String)>,
    /// What to do with a platform file you modified locally [default: ask, or fail without a terminal]
    #[arg(long, value_enum)]
    pub on_conflict: Option<ConflictPolicy>,
}

#[derive(clap::Args)]
pub struct ListArgs {
    /// Use cached data without fetching updates
    #[arg(long)]
    pub cached: bool,
    /// Show template source path or URL
    #[arg(long, short = 'x')]
    pub extended: bool,
}

#[derive(clap::Args)]
pub struct VersionsArgs {
    /// Template name (optional when --source is given)
    pub template: Option<String>,
    /// Override template source URL
    #[arg(long)]
    pub source: Option<String>,
    /// Use cached data without fetching updates
    #[arg(long)]
    pub cached: bool,
}

#[derive(clap::Args)]
pub struct ExtractArgs {
    /// Path to the existing project to convert into a template
    pub source: PathBuf,
    /// Where to write the template (default: ./template)
    pub output: Option<PathBuf>,
}

fn parse_var(s: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .ok_or_else(|| format!("invalid var '{s}': expected key=value"))
}
