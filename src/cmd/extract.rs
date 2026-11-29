use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input};
use owo_colors::OwoColorize;

use crate::cli::ExtractArgs;
use crate::constants::{FILES_DIR, JINJA_EXT, PROJECT_TOML, TEMPLATE_TOML};

const SCAFFOLD_SKIP: &[&str] = &[".git", PROJECT_TOML, TEMPLATE_TOML];

struct ScaffoldVar {
    name: String,
    description: String,
    default: String,
}

pub fn run(args: &ExtractArgs) -> Result<()> {
    let source = args
        .source
        .canonicalize()
        .with_context(|| format!("source directory not found: {}", args.source.display()))?;

    let output = args
        .output
        .clone()
        .unwrap_or_else(|| PathBuf::from("template"));

    if output.exists()
        && output
            .read_dir()
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
    {
        bail!(
            "output directory '{}' already exists and is not empty",
            output.display()
        );
    }

    let theme = ColorfulTheme::default();

    let (name, description) = prompt_template_meta(&theme, &source)?;
    let vars = prompt_variables(&theme)?;

    let files_dir = output.join(FILES_DIR);
    std::fs::create_dir_all(&files_dir).context("failed to create output directory")?;

    println!("\n{}", "Writing template.toml ...".dimmed());
    write_template_toml(&output, &name, &description, &vars)?;
    println!("  {} {}", "✓".green(), TEMPLATE_TOML);

    let all_files = collect_files(&source)?;

    println!(
        "{}",
        format!("\nCopying {} file(s) ...", all_files.len()).dimmed()
    );

    for file in &all_files {
        let rel = file.strip_prefix(&source).unwrap();

        let content = match std::fs::read_to_string(file) {
            Ok(c) => c,
            Err(_) => {
                let dst = files_dir.join(rel);
                ensure_parent(&dst)?;
                std::fs::copy(file, &dst)
                    .with_context(|| format!("failed to copy {}", file.display()))?;
                println!(
                    "  {} {} {}",
                    "✓".green(),
                    rel.display(),
                    "(binary)".dimmed()
                );
                continue;
            }
        };

        let new_content = apply_substitutions(&content, &vars);

        let mut dst = files_dir.join(rel);
        let ext = match dst.extension() {
            Some(e) => format!("{}.{}", e.to_str().unwrap_or(""), JINJA_EXT),
            None => JINJA_EXT.to_string(),
        };
        dst.set_extension(&ext);

        ensure_parent(&dst)?;
        std::fs::write(&dst, &new_content)
            .with_context(|| format!("failed to write {}", dst.display()))?;

        let label = dst.strip_prefix(&output).unwrap_or(dst.as_path());
        println!("  {} {}", "✓".green(), label.display());
    }

    println!("\n{}", "Done.".bold().green());
    Ok(())
}

fn prompt_template_meta(theme: &ColorfulTheme, source: &Path) -> Result<(String, String)> {
    let default_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("my-template")
        .to_string();

    let name: String = Input::with_theme(theme)
        .with_prompt("Template name")
        .default(default_name)
        .interact_text()?;

    let description: String = Input::with_theme(theme)
        .with_prompt("Description")
        .interact_text()?;

    Ok((name, description))
}

fn prompt_variables(theme: &ColorfulTheme) -> Result<Vec<ScaffoldVar>> {
    let mut vars: Vec<ScaffoldVar> = Vec::new();

    println!(
        "\n{}",
        "Add variables (leave name empty to finish):".dimmed()
    );

    loop {
        let name: String = Input::with_theme(theme)
            .with_prompt("Variable name")
            .allow_empty(true)
            .interact_text()?;

        if name.trim().is_empty() {
            break;
        }

        let description: String = Input::with_theme(theme)
            .with_prompt("Description")
            .interact_text()?;

        let default: String = Input::with_theme(theme)
            .with_prompt("Current value to replace")
            .interact_text()?;

        if default.is_empty() {
            eprintln!("{}", "  Current value cannot be empty, skipping.".yellow());
            continue;
        }

        let confirmed = Confirm::with_theme(theme)
            .with_prompt(format!(
                "Replace all occurrences of {:?} with {{{{ {name} }}}}?",
                default
            ))
            .default(true)
            .interact()?;

        if confirmed {
            vars.push(ScaffoldVar {
                name,
                description,
                default,
            });
        }
    }

    Ok(vars)
}

fn collect_files(source: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_files_recursive(source, source, &mut files)?;
    Ok(files)
}

fn collect_files_recursive(root: &Path, current: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(current)
        .with_context(|| format!("failed to read directory: {}", current.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        if SCAFFOLD_SKIP.iter().any(|skip| name_str == *skip) {
            continue;
        }

        if path.is_dir() {
            collect_files_recursive(root, &path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

fn apply_substitutions(content: &str, vars: &[ScaffoldVar]) -> String {
    vars.iter().fold(content.to_string(), |acc, var| {
        acc.replace(&var.default, &format!("{{{{ {} }}}}", var.name))
    })
}

fn write_template_toml(
    output: &Path,
    name: &str,
    description: &str,
    vars: &[ScaffoldVar],
) -> Result<()> {
    let mut toml = format!(
        "name = {}\ndescription = {}\n",
        toml_string(name),
        toml_string(description),
    );

    for var in vars {
        toml.push_str(&format!(
            "\n[[variables]]\nname = {}\ndescription = {}\ndefault = {}\n",
            toml_string(&var.name),
            toml_string(&var.description),
            toml_string(&var.default),
        ));
    }

    std::fs::write(output.join(TEMPLATE_TOML), toml).context("failed to write template.toml")
}

fn toml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory: {}", parent.display()))?;
    }
    Ok(())
}
