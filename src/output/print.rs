use owo_colors::OwoColorize;

pub fn success(msg: &str) {
    println!("{} {}", "✓".green().bold(), msg);
}

pub fn warning(msg: &str) {
    println!("{} {}", "!".yellow().bold(), msg);
}

pub fn info(msg: &str) {
    println!("  {msg}");
}
