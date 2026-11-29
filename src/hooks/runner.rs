use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use minijinja::Environment;

use super::types::Hook;
use crate::constants::{ENV_GIT_TERMINAL_PROMPT, ENV_TEKTON_VAR_PREFIX};

/// Runs hooks in order inside `project_dir`. A relative `exec` is looked up in
/// `template_dir` first (as documented), then in `project_dir`.
pub fn run_all(
    hooks: &[Hook],
    template_dir: &Path,
    project_dir: &Path,
    vars: &HashMap<String, String>,
) -> Result<()> {
    for hook in hooks {
        run(hook, template_dir, project_dir, vars)
            .with_context(|| format!("hook '{}' failed", hook.name))?;
    }
    Ok(())
}

fn run(
    hook: &Hook,
    template_dir: &Path,
    project_dir: &Path,
    vars: &HashMap<String, String>,
) -> Result<()> {
    let exec = resolve_exec(&hook.exec, template_dir, project_dir);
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

fn resolve_exec(exec: &str, template_dir: &Path, project_dir: &Path) -> String {
    [template_dir, project_dir]
        .iter()
        .map(|dir| dir.join(exec))
        .find(|candidate| candidate.is_file())
        // Absolute, because the hook runs with the project as its working
        // directory and a relative path would be resolved against that.
        .and_then(|path| path.canonicalize().ok())
        .map_or_else(
            || exec.to_string(),
            |path| path.to_string_lossy().to_string(),
        )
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
