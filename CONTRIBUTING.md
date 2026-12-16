# Contributing to pruf

Thanks for your interest in contributing. `pruf` is a small, deliberately
focused tool, so this guide is short.

## Project scope

v0.1.0 scope is frozen. In scope: `promptfooconfig.yaml` compatibility,
minijinja templating, the provider/prompt/test evaluation matrix, rate
limiting and retries, the embedded cache, deterministic assertions, and
reporting. Out of scope for now: red-teaming, a live web UI server, embedded
JS/Python runtimes, and remote dataset loaders. Read `ARCHITECTURE.md` before
proposing changes.

## Ground rules

- Use current stable Rust. The locked `redb` dependency requires Rust 1.90 or newer. No `unsafe` (forbidden by workspace lint).
- No `.unwrap()` / `.expect()` in non-test `pruf-core` code. Return structured
  `Result<T, PrufError>`.
- No new dependencies without discussion. YAML comes from `yaml_serde` (no
  `serde_yaml`/`serde_yml`), TLS from `rustls` (no `openssl`/`native-tls`), and
  the cache from `redb` + `blake3` (no `rusqlite`/`sqlx`).
- Never hardcode API keys or secrets. Reference environment variable names
  only.
- Keep unknown YAML fields visible: warn via `miette`, never silently drop.

## Development

Clone the repository and build from source.

```sh
git clone https://github.com/codercor/pruf.git
cd pruf
cargo build
```

Run the workspace checks before opening a PR.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All three must pass with zero errors and zero warnings. HTTP-related tests
use `wiremock`. Never add a test that hits a real external network service.

## Pull requests

1. Open an issue first for anything beyond a small fix, so design can be
   discussed.
2. Keep PRs small and focused. Include tests for new behavior.
3. Describe the change and how you verified it in the PR body.

## Reporting bugs

Open a GitHub issue with your `promptfooconfig.yaml` (redacted of secrets),
the `pruf` version, and the command you ran. Security issues should be reported privately via
[SECURITY.md](SECURITY.md).
