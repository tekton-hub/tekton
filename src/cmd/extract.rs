use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input};
use owo_colors::OwoColorize;

use crate::cli::ExtractArgs;
use crate::constants::{FILES_DIR, GIT_DIR, JINJA_ALT_EXT, JINJA_EXT, PROJECT_TOML, TEMPLATE_TOML};

const SCAFFOLD_SKIP: &[&str] = &[GIT_DIR, PROJECT_TOML, TEMPLATE_TOML];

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

        // Only files with a substitution become templates; the rest are copied
        // verbatim, so their own `{{ }}` (CI workflows, Helm charts) stays literal.
        // A file already named `*.j2` would be rendered by `init` anyway, so it is
        // always escaped into a template.
        let (templated, substituted) = to_template(&content, &vars);
        if !substituted && !has_jinja_extension(rel) {
            let dst = files_dir.join(rel);
            ensure_parent(&dst)?;
            std::fs::copy(file, &dst)
                .with_context(|| format!("failed to copy {}", file.display()))?;
            println!("  {} {}", "✓".green(), rel.display());
            continue;
        }

        let mut dst_name = files_dir.join(rel).into_os_string();
        dst_name.push(".");
        dst_name.push(JINJA_EXT);
        let dst = PathBuf::from(dst_name);

        ensure_parent(&dst)?;
        std::fs::write(&dst, &templated)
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
    collect_files_recursive(source, &mut files)?;
    Ok(files)
}

fn collect_files_recursive(current: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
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
            collect_files_recursive(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

fn has_jinja_extension(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some(JINJA_EXT) | Some(JINJA_ALT_EXT)
    )
}

/// Jinja openers that must stay literal text in an extracted template.
const JINJA_OPENERS: &[&str] = &["{{", "{%", "{#"];

/// Turns `content` into Jinja source that renders back to it exactly, with
/// each variable's current value replaced by its placeholder. Returns the
/// source and whether any value was substituted.
///
/// One left-to-right pass, preferring the longest value at each position, so
/// a value never matches inside another's placeholder. Jinja openers already
/// in the text are escaped, and so is a lone `{` right before a placeholder,
/// which would otherwise fuse with it into `{{{`.
fn to_template(content: &str, vars: &[ScaffoldVar]) -> (String, bool) {
    let mut by_length: Vec<&ScaffoldVar> = vars.iter().collect();
    by_length.sort_by_key(|var| std::cmp::Reverse(var.default.len()));

    let mut templated = String::with_capacity(content.len());
    let mut substituted = false;
    let mut rest = content;
    while let Some(ch) = rest.chars().next() {
        if let Some(var) = by_length.iter().find(|var| rest.starts_with(&var.default)) {
            templated.push_str(&format!("{{{{ {} }}}}", var.name));
            rest = &rest[var.default.len()..];
            substituted = true;
        } else if let Some(opener) = JINJA_OPENERS
            .iter()
            .find(|opener| rest.starts_with(**opener))
        {
            templated.push_str(&format!("{{{{ '{opener}' }}}}"));
            rest = &rest[opener.len()..];
        } else if ch == '{'
            && by_length
                .iter()
                .any(|var| rest[1..].starts_with(&var.default))
        {
            templated.push_str("{{ '{' }}");
            rest = &rest[1..];
        } else {
            templated.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    // The renderer drops one trailing newline; add one so the file keeps its own.
    if content.ends_with('\n') {
        templated.push('\n');
    }
    (templated, substituted)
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
    toml::Value::String(s.to_string()).to_string()
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory: {}", parent.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn var(name: &str, default: &str) -> ScaffoldVar {
        ScaffoldVar {
            name: name.to_string(),
            description: String::new(),
            default: default.to_string(),
        }
    }

    fn render(template: &str, vars: &[ScaffoldVar]) -> String {
        let values: HashMap<_, _> = vars
            .iter()
            .map(|v| (v.name.clone(), v.default.clone()))
            .collect();
        let mut env = minijinja::Environment::new();
        env.add_template("t", template).unwrap();
        env.get_template("t").unwrap().render(values).unwrap()
    }

    #[test]
    fn file_without_values_is_not_a_template() {
        assert!(!to_template("run: echo ${{ github.ref }}", &[var("name", "payments")]).1);
    }

    #[test]
    fn existing_jinja_syntax_renders_back_literally() {
        let vars = [var("name", "payments")];
        let content = "svc: payments # {# not a comment #} ${{ github.ref }} {% raw %}";

        let (template, _) = to_template(content, &vars);

        assert_eq!(render(&template, &vars), content);
    }

    #[test]
    fn brace_before_value_and_trailing_newline_render_back() {
        let vars = [var("name", "payments")];
        for content in [
            "svc = \"{payments}\"\n",
            "{payments}",
            "x\r\n{{payments}}\n",
        ] {
            let (template, substituted) = to_template(content, &vars);
            assert!(substituted);
            assert_eq!(render(&template, &vars), content, "template: {template:?}");
        }
    }

    #[test]
    fn longer_value_wins_and_values_never_nest() {
        let vars = [var("name", "name"), var("project_name", "project_name")];

        let (template, _) = to_template("project_name and name", &vars);

        assert_eq!(template, "{{ project_name }} and {{ name }}");
    }

    #[test]
    fn toml_strings_escape_control_characters() {
        let parsed: toml::Value =
            toml::from_str(&format!("x = {}", toml_string("a\n\"b\"\t"))).unwrap();
        assert_eq!(parsed["x"].as_str(), Some("a\n\"b\"\t"));
    }
}
