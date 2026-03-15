use anyhow::{bail, Result};

use crate::cli::ConfigCommands;
use crate::config::load::config_path as get_config_path;

const DEFAULT_CONFIG: &str = r#"# tekton configuration
# Location: ~/.config/tekton/config.toml

# --- Inline templates (personal use, no registry needed) ---
#
# [[templates]]
# name = "go-service"
# source = "git+file:///home/user/templates/go-service"
# description = "My Go service template"
#
# [[templates]]
# name = "rust-cli"
# source = "git+https://github.com/myusername/rust-cli-template"
# description = "Rust CLI with clap"

# --- Registries (shared within a team or organisation) ---
#
# [[registries]]
# url = "https://raw.githubusercontent.com/myorg/tekton-registry/main/registry.toml"

# --- Optional settings ---
#
# cache_ttl_seconds = 3600   # how long registry cache is valid (default: 1 hour)
# hooks_enabled = true       # run pre/post hooks on init and update (default: true)
# on_dirty_repo = "abort"    # what to do if git repo has uncommitted changes:
#                            #   "abort" (default) | "warn" | "ignore"
# netrc_path = "/home/user/.netrc"  # custom path to .netrc for auth
"#;

pub fn run(command: &ConfigCommands) -> Result<()> {
    match command {
        ConfigCommands::Init => init(),
        ConfigCommands::Path => {
            println!("{}", get_config_path().display());
            Ok(())
        }
    }
}

fn init() -> Result<()> {
    let path = get_config_path();

    if path.exists() {
        bail!(
            "config already exists: {}\nTo edit it, open the file directly.",
            path.display()
        );
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    std::fs::write(&path, DEFAULT_CONFIG)?;

    println!("created {}", path.display());
    Ok(())
}

