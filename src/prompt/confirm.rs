use anyhow::Result;
use dialoguer::Select;
use dialoguer::theme::ColorfulTheme;

use crate::diff::FileDiff;
use crate::diff::display;

pub fn resolve_conflict(diff: &FileDiff) -> Result<bool> {
    // The template removed a file the user changed: say so, and make keeping
    // it the default so Enter never deletes local work.
    let deletes = diff.template_content.is_none();
    let (accept, default) = if deletes {
        ("y — delete the file, as the template did", 1)
    } else {
        ("y — accept template change (overwrite)", 0)
    };
    loop {
        let selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt(format!(
                "'{}' is locally modified — what do you want to do?",
                diff.path
            ))
            .items(&[
                accept,
                "n — keep your file",
                "diff — show diff and decide again",
            ])
            .default(default)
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
