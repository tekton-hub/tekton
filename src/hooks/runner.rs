use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use minijinja::Environment;

use super::types::Hook;
use crate::constants::{ENV_GIT_TERMINAL_PROMPT, ENV_TEKTON_VAR_PREFIX};

pub fn run_all(hooks: &[Hook], project_dir: &Path, vars: &HashMap<String, String>) -> Result<()> {
    for hook in hooks {
        run(hook, project_dir, vars).with_context(|| format!("hook '{}' failed", hook.name))?;
    }
    Ok(())
}

fn run(hook: &Hook, project_dir: &Path, vars: &HashMap<String, String>) -> Result<()> {
    let exec = resolve_exec(&hook.exec, project_dir);
    let args: Vec<String> = hook
        .args
        .iter()
        .map(|a| substitute(a, vars))
        .collect::<Result<_>>()?;

    let status = Command::new(&exec)
        .args(&args)
        .current_dir(project_dir)
        .env(ENV_GIT_TERMINAL_PROMPT, "0")
        .envs(vars_to_env(vars))
        .status()
        .with_context(|| format!("failed to execute: {exec}"))?;

    if !status.success() {
        bail!("exited with status {}", status.code().unwrap_or(-1));
    }

    Ok(())
}

fn resolve_exec(exec: &str, project_dir: &Path) -> String {
    let candidate = project_dir.join(exec);
    if candidate.exists() {
        candidate.to_string_lossy().to_string()
    } else {
        exec.to_string()
    }
}

fn substitute(arg: &str, vars: &HashMap<String, String>) -> Result<String> {
    let mut env = Environment::new();
    env.add_template("t", arg)
        .context("invalid template syntax in hook arg")?;
    env.get_template("t")
        .unwrap()
        .render(vars)
        .context("failed to render hook arg")
}

fn vars_to_env(vars: &HashMap<String, String>) -> HashMap<String, String> {
    vars.iter()
        .map(|(k, v)| {
            (
                format!("{}{}", ENV_TEKTON_VAR_PREFIX, k.to_uppercase()),
                v.clone(),
            )
        })
        .collect()
}
