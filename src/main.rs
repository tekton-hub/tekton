mod auth;
mod cli;
mod cmd;
mod config;
mod constants;
mod diff;
mod hooks;
mod output;
mod project;
mod prompt;
mod registry;
mod safe_path;
mod template;
mod update;

use clap::Parser;
use owo_colors::OwoColorize;

use cli::{Cli, Commands};

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("{}: {e:#}", "error".red());
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    output::set_verbose(cli.verbose);

    if let Commands::Config(args) = &cli.command {
        return cmd::config::run(&args.command);
    }

    let config = config::load()?;

    match cli.command {
        Commands::List(args) => cmd::list::run(&args, &config),
        Commands::Init(args) => cmd::init::run(&args, &config),
        Commands::Update(args) => cmd::update::run(&args, &config),
        Commands::Versions(args) => cmd::versions::run(&args, &config),
        Commands::Extract(args) => cmd::extract::run(&args),
        Commands::Status => cmd::status::run(),
        Commands::Diff => {
            // `diff` reports "updates available" as exit 1 (like `git diff --exit-code`),
            // so its errors use 2 to stay distinguishable in CI.
            let code = cmd::diff::run().unwrap_or_else(|e| {
                eprintln!("{}: {e:#}", "error".red());
                cmd::diff::EXIT_ERROR
            });
            std::process::exit(code);
        }
        Commands::Config(_) => unreachable!(),
    }
}
