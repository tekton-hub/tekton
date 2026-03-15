use std::path::Path;

use anyhow::{bail, Context, Result};

pub fn prepare_destination(dir: &Path, force: bool) -> Result<()> {
    if dir.exists() {
        let is_empty = dir
            .read_dir()
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);

        if !is_empty && !force {
            bail!(
                "directory '{}' already exists and is not empty. \
                 Specify an empty target directory or use --force to initialize into it anyway.",
                dir.display()
            );
        }
    } else {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("failed to create directory: {}", dir.display()))?;
    }
    Ok(())
}
