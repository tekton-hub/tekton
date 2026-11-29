use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Input, Select};
use regex::Regex;

use crate::template::Variable;

/// Resolves every variable from `overrides`, then by prompting. When not
/// `interactive` (no terminal, or `--yes`), a missing variable takes its
/// default, and one without a default is an error naming where to set it.
pub fn collect(
    variables: &[Variable],
    overrides: &HashMap<String, String>,
    interactive: bool,
) -> Result<HashMap<String, String>> {
    let mut values: HashMap<String, String> = overrides.clone();
    let theme = ColorfulTheme::default();

    for var in variables {
        if let Some(v) = overrides.get(&var.name) {
            validate_override(var, v)?;
        } else if interactive {
            values.insert(var.name.clone(), prompt_variable(&theme, var)?);
        } else {
            let default = var.default.as_ref().with_context(|| {
                format!(
                    "variable '{}' has no default and cannot be asked for in non-interactive mode; \
                     pass it with --var {}=<value> (init) or add it under [vars] in project.toml (update)",
                    var.name, var.name
                )
            })?;
            validate_override(var, default)?;
            values.insert(var.name.clone(), default.clone());
        }
    }

    Ok(values)
}

fn prompt_variable(theme: &ColorfulTheme, var: &Variable) -> Result<String> {
    let prompt = format!("{} — {}", var.name, var.description);

    if !var.choices.is_empty() {
        return prompt_select(theme, &prompt, var);
    }

    if let Some(pattern) = &var.validate {
        return prompt_with_validation(theme, &prompt, var, pattern);
    }

    prompt_free(theme, &prompt, var)
}

fn prompt_select(theme: &ColorfulTheme, prompt: &str, var: &Variable) -> Result<String> {
    let default_idx = var
        .default
        .as_ref()
        .and_then(|d| var.choices.iter().position(|c| c == d))
        .unwrap_or(0);

    let idx = Select::with_theme(theme)
        .with_prompt(prompt)
        .items(&var.choices)
        .default(default_idx)
        .interact()?;

    Ok(var.choices[idx].clone())
}

fn prompt_with_validation(
    theme: &ColorfulTheme,
    prompt: &str,
    var: &Variable,
    pattern: &str,
) -> Result<String> {
    let re = Regex::new(pattern)
        .with_context(|| format!("invalid regex in variable '{}': {}", var.name, pattern))?;

    let error_msg = var
        .validate_message
        .clone()
        .unwrap_or_else(|| format!("must match pattern: {pattern}"));

    let mut input = Input::<String>::with_theme(theme)
        .with_prompt(prompt)
        .validate_with(move |s: &String| {
            if re.is_match(s) {
                Ok(())
            } else {
                Err(error_msg.clone())
            }
        });

    if let Some(default) = &var.default {
        input = input.default(default.clone()).show_default(true);
    }

    Ok(input.interact_text()?)
}

fn prompt_free(theme: &ColorfulTheme, prompt: &str, var: &Variable) -> Result<String> {
    let mut input = Input::<String>::with_theme(theme).with_prompt(prompt);

    if let Some(default) = &var.default {
        input = input.default(default.clone()).show_default(true);
    }

    Ok(input.interact_text()?)
}

/// Validates a `--var` override against the variable's constraints.
fn validate_override(var: &Variable, value: &str) -> Result<()> {
    if !var.choices.is_empty() && !var.choices.iter().any(|c| c == value) {
        bail!(
            "invalid value '{}' for '{}': must be one of [{}]",
            value,
            var.name,
            var.choices.join(", ")
        );
    }

    if let Some(pattern) = &var.validate {
        let re = Regex::new(pattern)
            .with_context(|| format!("invalid regex in variable '{}': {}", var.name, pattern))?;
        if !re.is_match(value) {
            let msg = var.validate_message.as_deref().unwrap_or(pattern.as_str());
            bail!("invalid value '{}' for '{}': {}", value, var.name, msg);
        }
    }

    Ok(())
}

/// Warns about `--var` keys the template does not declare: most likely a typo,
/// which would otherwise be saved silently while the real variable takes its
/// default.
pub fn warn_undeclared<'a>(variables: &[Variable], keys: impl IntoIterator<Item = &'a String>) {
    for key in keys {
        if !variables.iter().any(|var| &var.name == key) {
            crate::output::warning(&format!(
                "--var {key}: the template declares no such variable"
            ));
        }
    }
}
