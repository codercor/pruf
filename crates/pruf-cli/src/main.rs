mod cache_cmd;
mod eval_cmd;
mod view_cmd;

use clap::{Args, Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};

/// `pruf` — Zero-Node.js, single-binary Rust drop-in LLM evaluation engine
/// for `promptfooconfig.yaml`.
#[derive(Debug, Parser)]
#[command(name = "pruf", version = pruf_core::VERSION, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Evaluate a promptfoo configuration.
    Eval(EvalArgs),
    /// Print an HTML report path, converting a JSON report if needed.
    View { report: PathBuf },
    /// Inspect or clear the local evaluation cache.
    Cache {
        #[command(subcommand)]
        action: CacheAction,
        #[arg(long, global = true, default_value = ".pruf-cache.redb")]
        cache_path: PathBuf,
    },
}

#[derive(Debug, Subcommand, Clone, Copy)]
enum CacheAction {
    Stats,
    Clear,
}

#[derive(Debug, Args)]
struct EvalArgs {
    #[arg(short, long, default_value = "promptfooconfig.yaml")]
    config: PathBuf,
    #[arg(short = 'j', long, default_value_t = 4)]
    concurrency: usize,
    /// Override requests per second for each evaluation provider (unlimited by default).
    #[arg(long, value_name = "RPS")]
    rate_limit: Option<std::num::NonZeroU32>,
    /// Write a .json, .xml or .html report. Repeat for multiple formats.
    #[arg(short, long)]
    output: Vec<PathBuf>,
    #[arg(long)]
    no_cache: bool,
    #[arg(long, default_value = ".pruf-cache.redb")]
    cache_path: PathBuf,
    /// Surface the first job error as a diagnostic after writing reports.
    #[arg(long)]
    fail_on_error: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Eval(args) => match eval_cmd::run(args).await {
            Ok(code) => ExitCode::from(code),
            Err(error) => report_error(error),
        },
        Command::View { report } => match view_cmd::run(&report) {
            Ok(path) => {
                println!("{}", path.display());
                ExitCode::SUCCESS
            }
            Err(error) => report_error(error),
        },
        Command::Cache { action, cache_path } => match cache_cmd::run(action, &cache_path).await {
            Ok(message) => {
                println!("{message}");
                ExitCode::SUCCESS
            }
            Err(error) => report_error(error),
        },
    }
}

fn report_error(error: pruf_core::PrufError) -> ExitCode {
    let report = miette::Report::new(error);
    eprintln!("{report:?}");
    ExitCode::from(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn eval_rate_limit_requires_positive_rps() {
        let Command::Eval(args) = Cli::try_parse_from(["pruf", "eval", "--rate-limit", "5"])
            .unwrap()
            .command
        else {
            panic!("expected eval");
        };
        assert_eq!(args.rate_limit.unwrap().get(), 5);
        assert!(Cli::try_parse_from(["pruf", "eval", "--rate-limit", "0"]).is_err());
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
