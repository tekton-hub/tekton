use owo_colors::OwoColorize;
use similar::{ChangeTag, DiffTag, TextDiff};

use super::compute::FileDiff;

pub fn print_unified(diff: &FileDiff) {
    let old = String::from_utf8_lossy(diff.local_content.as_deref().unwrap_or_default());
    let new = String::from_utf8_lossy(diff.template_content.as_deref().unwrap_or_default());

    let (header_old, header_new) = if diff.local_content.is_none() {
        ("/dev/null".to_string(), format!("b/{}", diff.path))
    } else if diff.template_content.is_none() {
        (format!("a/{}", diff.path), "/dev/null".to_string())
    } else {
        (format!("a/{}", diff.path), format!("b/{}", diff.path))
    };

    println!(
        "{}",
        format!("diff --git a/{} b/{}", diff.path, diff.path).bold()
    );
    println!("{}", format!("--- {header_old}").bold());
    println!("{}", format!("+++ {header_new}").bold());

    let text_diff = TextDiff::from_lines(old.as_ref(), new.as_ref());

    for group in text_diff.grouped_ops(3) {
        let old_start = group.first().unwrap().old_range().start + 1;
        let new_start = group.first().unwrap().new_range().start + 1;

        let old_len: usize = group
            .iter()
            .map(|op| match op.tag() {
                DiffTag::Equal | DiffTag::Delete | DiffTag::Replace => op.old_range().len(),
                DiffTag::Insert => 0,
            })
            .sum();

        let new_len: usize = group
            .iter()
            .map(|op| match op.tag() {
                DiffTag::Equal | DiffTag::Insert | DiffTag::Replace => op.new_range().len(),
                DiffTag::Delete => 0,
            })
            .sum();

        println!(
            "{}",
            format!("@@ -{old_start},{old_len} +{new_start},{new_len} @@").cyan()
        );

        for op in &group {
            for change in text_diff.iter_changes(op) {
                let line = change.value();
                let line = line.strip_suffix('\n').unwrap_or(line);
                match change.tag() {
                    ChangeTag::Insert => println!("{}", format!("+{line}").green()),
                    ChangeTag::Delete => println!("{}", format!("-{line}").red()),
                    ChangeTag::Equal => println!(" {line}"),
                }
            }
        }
    }
}
