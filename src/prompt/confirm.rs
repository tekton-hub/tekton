use anyhow::Result;
use dialoguer::Select;
use dialoguer::theme::ColorfulTheme;

use crate::diff::display;
use crate::diff::FileDiff;

pub fn resolve_conflict(diff: &FileDiff) -> Result<bool> {
    loop {
        let selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt(format!(
                "'{}' is locally modified — what do you want to do?",
                diff.path
            ))
            .items(&[
                "y — accept template change (overwrite)",
                "n — skip this file",
                "diff — show diff and decide again",
            ])
            .default(0)
            .interact()?;

        match selection {
            0 => return Ok(true),
            1 => return Ok(false),
            2 => {
                display::print_unified(diff);
            }
            _ => unreachable!(),
        }
    }
}
