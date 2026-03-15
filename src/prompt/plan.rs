use anyhow::Result;
use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;

use crate::update::plan::UpdatePlan;

pub fn display_and_confirm(plan: &UpdatePlan) -> Result<bool> {
    crate::cmd::diff::print_plan(plan, false);

    let confirmed = Confirm::with_theme(&ColorfulTheme::default())
        .with_prompt("Proceed?")
        .default(true)
        .interact()?;

    Ok(confirmed)
}
