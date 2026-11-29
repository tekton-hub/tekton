use std::path::Path;

use owo_colors::OwoColorize;

use crate::constants::{MIGRATION_MD, MIGRATION_SEPARATOR_WIDTH};

pub fn display_if_present(template_dir: &Path) {
    let path = template_dir.join(MIGRATION_MD);
    if !path.exists() {
        return;
    }

    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return,
    };

    println!(
        "\n{}",
        "═".repeat(MIGRATION_SEPARATOR_WIDTH).yellow().bold()
    );
    println!(
        "{}",
        "  MIGRATION REQUIRED — read carefully".yellow().bold()
    );
    println!(
        "{}\n",
        "═".repeat(MIGRATION_SEPARATOR_WIDTH).yellow().bold()
    );
    println!("{content}");
    println!("{}", "═".repeat(MIGRATION_SEPARATOR_WIDTH).yellow().bold());
}
