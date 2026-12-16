use super::EvalArgs;
use comfy_table::{Cell, Color, Table};
use indicatif::ProgressBar;
use owo_colors::OwoColorize;
use pruf_core::PrufError;
use pruf_core::cache::CacheStore;
use pruf_core::config::load_config;
use pruf_core::report::{self, EvalReport, EvalRow};
use pruf_core::runner::{self, EvalEvent};
use std::io::IsTerminal;
use std::path::Path;
use tokio::sync::mpsc;

/// Mirrors the runner's upper bound so a typo cannot spawn unbounded work.
const MAX_CONCURRENCY: usize = 1024;

const SUPPORTED_EXTENSIONS: [&str; 3] = ["json", "xml", "html"];

pub(super) async fn run(args: EvalArgs) -> Result<u8, PrufError> {
    if args.concurrency == 0 || args.concurrency > MAX_CONCURRENCY {
        return Err(PrufError::Config(format!(
            "concurrency must be between 1 and {MAX_CONCURRENCY}, got {}",
            args.concurrency
        )));
    }
    for path in &args.output {
        validate_output_extension(path)?;
    }
    let mut plan = load_config(&args.config)?;
    if let Some(rps) = args.rate_limit {
        for provider in &mut plan.providers {
            provider.config.rate_limit_rps = Some(rps);
        }
    }
    let total = (plan.providers.len() as u64)
        .saturating_mul(plan.prompts.len() as u64)
        .saturating_mul(plan.tests.len() as u64);
    let cache = if args.no_cache {
        CacheStore::disabled()
    } else {
        CacheStore::open(&args.cache_path)?
    };
    let (events_tx, mut events_rx) = mpsc::channel::<EvalEvent>(args.concurrency * 4);
    let task = tokio::spawn(runner::run(plan, args.concurrency, cache, Some(events_tx)));
    let progress = ProgressBar::new(total);
    progress.set_message("evaluating");
    while let Some(event) = events_rx.recv().await {
        match event {
            EvalEvent::JobStarted(_) => {}
            EvalEvent::JobCompleted(_) => progress.inc(1),
            EvalEvent::Warning(warning) => {
                let diagnostic = miette::Report::new(warning);
                progress.suspend(|| eprintln!("{diagnostic:?}"));
            }
        }
    }
    progress.finish_and_clear();
    let report = task.await.map_err(|error| {
        PrufError::Io(std::io::Error::other(format!(
            "evaluation task failed: {error}"
        )))
    })??;
    for path in &args.output {
        write_report(&report, path)?;
    }
    print_failures(&report);
    print_results(&report);
    if args.fail_on_error {
        if let Some(row) = report.results.iter().find(|row| row.error.is_some()) {
            return Err(PrufError::Provider {
                message: format!(
                    "job #{} [{}]: {}",
                    row.index,
                    row.provider,
                    row.error.as_deref().unwrap_or("unknown error")
                ),
                status: None,
                transient: false,
            });
        }
    }
    let stats = &report.stats;
    let code = if stats.errors > 0 {
        2
    } else if stats.failed > 0 {
        1
    } else {
        0
    };
    Ok(code)
}

fn extension_of(path: &Path) -> &str {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
}

fn validate_output_extension(path: &Path) -> Result<(), PrufError> {
    let ext = extension_of(path);
    if SUPPORTED_EXTENSIONS.contains(&ext) {
        Ok(())
    } else {
        let shown = if ext.is_empty() { "<none>" } else { ext };
        Err(PrufError::Report(format!(
            "unsupported output format `{shown}` for `{}`; expected .json, .xml or .html",
            path.display()
        )))
    }
}

fn write_report(report: &EvalReport, path: &Path) -> Result<(), PrufError> {
    let content = match extension_of(path) {
        "json" => report::json::render(report)?,
        "xml" => report::junit::render(report)?,
        "html" => report::html::render(report)?,
        _ => return validate_output_extension(path).map(drop),
    };
    std::fs::write(path, content)?;
    println!("wrote {}", path.display());
    Ok(())
}

fn print_failures(report: &EvalReport) {
    for row in &report.results {
        let label = format!(
            "job #{} [{}] (prompt {})",
            row.index, row.provider, row.prompt_index
        );
        match row.error.as_deref() {
            Some(error) => eprintln!("{label}: {error}"),
            None if !row.passed => {
                for assertion in row.assertions.iter().filter(|a| !a.passed) {
                    eprintln!("{label}: assertion failed: {}", assertion.reason);
                }
            }
            None => {}
        }
    }
}

fn print_results(report: &EvalReport) {
    let mut table = Table::new();
    table.set_header([
        "provider",
        "prompt",
        "test",
        "status",
        "score",
        "latency (ms)",
        "tokens",
        "cost (usd)",
        "cached",
    ]);
    for row in &report.results {
        table.add_row([
            Cell::new(&row.provider),
            Cell::new(row.prompt_index),
            Cell::new(
                row.description
                    .clone()
                    .unwrap_or_else(|| format!("#{}", row.test_index)),
            ),
            status_cell(row),
            Cell::new(format!("{:.2}", row.score)),
            Cell::new(row.response.as_ref().map_or_else(
                || "-".to_string(),
                |response| response.latency_ms.to_string(),
            )),
            Cell::new(row.response.as_ref().map_or_else(
                || "-".to_string(),
                |response| response.total_tokens.to_string(),
            )),
            Cell::new(cost_cell(row)),
            Cell::new(if row.cached { "yes" } else { "no" }),
        ]);
    }
    println!("{table}");
    print_summary(report);
}

fn status_cell(row: &EvalRow) -> Cell {
    if row.error.is_some() {
        Cell::new("ERROR").fg(Color::Yellow)
    } else if row.passed {
        Cell::new("PASS").fg(Color::Green)
    } else {
        Cell::new("FAIL").fg(Color::Red)
    }
}

fn cost_cell(row: &EvalRow) -> String {
    match row.response.as_ref().and_then(|response| response.cost_usd) {
        Some(cost) => format!("{cost:.6}"),
        None => "-".to_string(),
    }
}

fn print_summary(report: &EvalReport) {
    let stats = &report.stats;
    let pass_rate = stats.pass_rate * 100.0;
    let average_latency = if stats.total == 0 {
        0
    } else {
        stats.total_latency_ms / stats.total as u64
    };
    let cost = cost_summary(report);
    let line = format!(
        "{} passed, {} failed, {} errors out of {} ({pass_rate:.1}%) | {cached} cached | {tokens} tokens | avg {average_latency} ms/job | cost {cost}",
        stats.passed,
        stats.failed,
        stats.errors,
        stats.total,
        cached = stats.cached,
        tokens = stats.total_tokens,
    );
    if std::io::stdout().is_terminal() {
        let line = if stats.errors > 0 {
            line.yellow().to_string()
        } else if stats.failed > 0 {
            line.red().to_string()
        } else {
            line.green().to_string()
        };
        println!("{line}");
    } else {
        println!("{line}");
    }
}

fn cost_summary(report: &EvalReport) -> String {
    let has_known_cost = report
        .results
        .iter()
        .any(|row| row.response.as_ref().and_then(|r| r.cost_usd).is_some());
    if has_known_cost {
        format!("${:.6}", report.stats.total_cost_usd)
    } else {
        "n/a".to_string()
    }
}
