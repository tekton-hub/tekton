use std::collections::HashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use minijinja::Environment;

use super::types::TemplateMode;
use crate::constants::{FILES_DIR, JINJA_ALT_EXT, JINJA_EXT};
use crate::output;
use crate::safe_path;

/// What every rendered file of one `render_dir` call shares.
struct RenderTarget<'a> {
    dst_root: &'a Path,
    vars: &'a HashMap<String, String>,
    mode: &'a TemplateMode,
    platform_files: HashSet<PathBuf>,
}

/// Renders a template's `files/` into `dst`. A file that already exists in
/// `dst` is overwritten only if it is a platform file; anything else there
/// belongs to the user and is kept (this is what `init --force` relies on).
pub fn render_dir(
    src: &Path,
    dst: &Path,
    vars: &HashMap<String, String>,
    mode: &TemplateMode,
    platform_files: &[String],
) -> Result<()> {
    let files_dir = src.join(FILES_DIR);
    if !files_dir.exists() {
        return Ok(());
    }
    safe_path::ensure_no_symlink(src, Path::new(FILES_DIR))?;

    let target = RenderTarget {
        dst_root: dst,
        vars,
        mode,
        platform_files: platform_files
            .iter()
            .map(|file| safe_path::relative(Path::new(file)))
            .collect::<Result<_>>()?,
    };
    walk_and_render(&files_dir, &files_dir, &target)
}

fn walk_and_render(root: &Path, current: &Path, target: &RenderTarget) -> Result<()> {
    for entry in std::fs::read_dir(current)
        .with_context(|| format!("failed to read directory: {}", current.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;

        // A symlink could point outside the template (leaking host files into the
        // project) or back at an ancestor (infinite recursion).
        if file_type.is_symlink() {
            bail!(
                "symlinks are not supported in templates: {}",
                path.display()
            );
        }

        if file_type.is_dir() {
            walk_and_render(root, &path, target)?;
        } else {
            render_file(root, &path, target)?;
        }
    }
    Ok(())
}

fn render_file(root: &Path, src_file: &Path, target: &RenderTarget) -> Result<()> {
    let RenderTarget {
        dst_root,
        vars,
        mode,
        ..
    } = *target;
    let relative = src_file.strip_prefix(root).context("path strip failed")?;
    let is_template = is_template_file(src_file);

    let dst_relative = if is_template {
        strip_template_extension(relative)
    } else {
        relative.to_path_buf()
    };

    let dst_relative = render_path(&dst_relative, vars)
        .with_context(|| format!("failed to render path: {}", dst_relative.display()))?;
    let dst_relative = safe_path::relative(&dst_relative).with_context(|| {
        format!(
            "unsafe destination for template file: {}",
            relative.display()
        )
    })?;
    safe_path::ensure_no_symlink(dst_root, &dst_relative)?;

    let dst_file = dst_root.join(&dst_relative);
    if dst_file.exists() && !target.platform_files.contains(&dst_relative) {
        output::info(&format!("kept existing file: {}", dst_relative.display()));
        return Ok(());
    }

    if let Some(parent) = dst_file.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory: {}", parent.display()))?;
    }

    if is_rendered(src_file, mode) {
        let rendered = render_file_content(src_file, vars)?;
        std::fs::write(&dst_file, rendered)
            .with_context(|| format!("failed to write: {}", dst_file.display()))?;
    } else {
        std::fs::copy(src_file, &dst_file)
            .with_context(|| format!("failed to copy: {}", src_file.display()))?;
    }

    Ok(())
}

fn render_path(path: &Path, vars: &HashMap<String, String>) -> Result<std::path::PathBuf> {
    let s = path.to_string_lossy();
    let rendered = apply_template(&s, vars)?;
    Ok(std::path::PathBuf::from(rendered))
}

fn apply_template(content: &str, vars: &HashMap<String, String>) -> Result<String> {
    let mut env = Environment::new();
    env.add_template("t", content)
        .context("invalid template syntax")?;
    let tmpl = env.get_template("t").unwrap();
    tmpl.render(vars).context("template rendering failed")
}

fn is_template_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some(JINJA_EXT) | Some(JINJA_ALT_EXT)
    )
}

fn strip_template_extension(path: &Path) -> std::path::PathBuf {
    let stem = path.file_stem().unwrap_or_default();
    match path.parent() {
        Some(parent) if parent != Path::new("") => parent.join(stem),
        _ => Path::new(stem).to_path_buf(),
    }
}

/// Whether `src_file` goes through Jinja rather than being copied verbatim.
/// This is the single rule shared by `init` and by update diffs, so both see
/// the same bytes for the same template file.
pub fn is_rendered(src_file: &Path, mode: &TemplateMode) -> bool {
    is_template_file(src_file) || matches!(mode, TemplateMode::All)
}

/// Renders a template file; any read or render error is fatal rather than
/// silently falling back to the raw template source.
pub fn render_file_content(src_file: &Path, vars: &HashMap<String, String>) -> Result<String> {
    let content = std::fs::read_to_string(src_file)
        .with_context(|| format!("failed to read template file: {}", src_file.display()))?;
    apply_template(&content, vars)
        .with_context(|| format!("failed to render: {}", src_file.display()))
}
