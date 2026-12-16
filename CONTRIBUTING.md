# Contributing to pruf

Thanks for your interest in contributing. `pruf` is a small, deliberately
focused tool, so this guide is short.

## Project scope

v0.1.0 scope is frozen. In scope: `promptfooconfig.yaml` compatibility,
minijinja templating, the provider/prompt/test evaluation matrix, rate
limiting and retries, the embedded cache, deterministic assertions, and
reporting. Out of scope for now: red-teaming, a live web UI server, embedded
JS/Python runtimes, and remote dataset loaders. Read `AGENTS.md` for the full
engineering rules before proposing changes.

## Ground rules

- Rust 2024 edition, MSRV 1.85. No `unsafe` (forbidden by workspace lint).
- No `.unwrap()` / `.expect()` outside tests; return structured
  `Result<T, PrufError>`.
- No new dependencies without discussion. YAML comes from `yaml_serde`, TLS
  from `rustls`, the cache from `redb` + `blake3` — see `AGENTS.md` for the
  full crate policy and hard bans.
- Never hardcode API keys or secrets. Reference environment variable names
  only.
- Keep unknown YAML fields visible: warn via `miette`, never silently drop.

## Development

Clone the repository and build from source:

```sh
git clone https://github.com/codercor/pruf.git
cd pruf
cargo build
```

Before opening a PR, run:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All three must pass with zero errors and zero warnings. HTTP-related tests
use `wiremock`; never add a test that hits a real external network service.

## Pull requests

1. Open an issue first for anything beyond a small fix, so design can be
   discussed.
2. Keep PRs small and focused; include tests for new behavior.
3. Describe the change and how you verified it in the PR body.

## Reporting bugs

Open a GitHub issue with your `promptfooconfig.yaml` (redacted of secrets),
the `pruf` version, and the command you ran. Security issues follow
[SECURITY.md](SECURITY.md), not public issues.
