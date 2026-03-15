pub mod migration;
pub mod print;

pub use migration::display_if_present as show_migration;
pub use print::{info, success, warning};

use std::sync::atomic::{AtomicBool, Ordering};

static VERBOSE: AtomicBool = AtomicBool::new(false);

pub fn set_verbose(v: bool) {
    VERBOSE.store(v, Ordering::Relaxed);
}

pub fn is_verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

/// Print a progress line to stderr only when --verbose is active.
pub fn progress(msg: &str) {
    if is_verbose() {
        eprint!("{msg}");
    }
}

/// Print a progress completion line to stderr only when --verbose is active.
pub fn progress_done(msg: &str) {
    if is_verbose() {
        eprintln!("{msg}");
    }
}
