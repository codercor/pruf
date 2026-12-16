# pruf

[![CI](https://github.com/codercor/pruf/actions/workflows/ci.yml/badge.svg)](https://github.com/codercor/pruf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)
[![Zero Node.js](https://img.shields.io/badge/zero-Node.js-success.svg)](https://github.com/codercor/pruf)

**pruf** runs the supported subset of `promptfooconfig.yaml` as one Rust binary, with parallel evaluation, embedded caching, HTML and JUnit reports, and a CI exit code.

Why: prompt evaluation in CI should not depend on a Node.js toolchain. pruf parses promptfoo configs, renders prompts with minijinja, runs the provider x prompt x test matrix in parallel, and gates your pipeline on the result.

## Quickstart

With pruf already [installed](#installation) and the model pulled on a running [Ollama](https://ollama.com) instance (see [examples/quickstart](examples/quickstart) for prerequisites), this takes about 30 seconds and needs no API key.

```sh
cd examples/quickstart
pruf eval --no-cache -o report.html -o junit.xml
open report.html
```

The config it runs, from `examples/quickstart/promptfooconfig.yaml`

```yaml
description: pruf quickstart — local Ollama qwen3-vl:2b, no API key required

prompts:
  - file://prompts/assistant.txt

providers:
  - id: ollama:chat:qwen3-vl:2b
    config:
      temperature: 0

defaultTest:
  assert:
    - type: contains-any
      value:
        - "yes"
        - "no"

tests: file://tests.csv
```

Summary line from an actual run against local Ollama

```
3 passed, 0 failed, 0 errors out of 3 (100.0%) | 0 cached | 955 tokens | avg 5818 ms/job | cost $0.000000
```

The [quickstart example](examples/quickstart) also covers a GitHub Actions CI setup in [examples/ci-github-actions](examples/ci-github-actions).

![pruf terminal table showing three passing Ollama evaluations with latency, token, and cost columns](docs/quickstart.png)

## Installation

From a checkout, while the crate is not yet on crates.io

```sh
git clone https://github.com/codercor/pruf.git
cargo install --locked --path pruf/crates/pruf-cli
```

After publication

```sh
# Homebrew tap
brew install codercor/tap/pruf

# GitHub release installer
curl -fsSL https://github.com/codercor/pruf/releases/download/v0.1.0/pruf-cli-installer.sh | sh

# PyPI (the pruf name on PyPI belongs to another project, so the package is pruf-eval)
uvx --from pruf-eval pruf eval
pip install pruf-eval

# npm (same naming situation, and Node is only needed to launch the binary)
npx --yes --package=pruf-eval -- pruf eval
```

## Benchmark

| Measurement | pruf 0.1.0 | promptfoo 0.128.0 |
| --- | --- | --- |
| `--version` startup, warm filesystem (mean) | 4.6 ms | 708.5 ms |
| 100-case loopback eval, `-j 16 --no-cache` (mean, 5 runs) | 9.210 s | 1.072 s |
| Peak RSS, single 100-case eval under `/usr/bin/time -l` | 13.4 MiB | 263.4 MiB |
| Distributable size | 19.8 MiB binary | npm package tree |

promptfoo finishes the mock eval faster because pruf deliberately rate-limits each provider to 10 requests per second with an initial burst, even at `-j 16`, so this row measures pruf's rate limiter floor rather than its request capacity.

Methodology: measured on macOS 27.2.1, Apple M4 Pro, 24 GiB, arm64, Rust 1.100.1 release build of pruf 0.1.0, versus promptfoo 0.128.0 fetched from npm and run directly on Node 26.7.0. Timings are hyperfine 2.0.0 means over fresh processes with a warm filesystem. The eval benchmark uses a 100-case config against a loopback OpenAI-compatible mock server with `--no-cache -j 16` (promptfoo also `--no-write`).

Reproduce it with `cargo build --release --locked` and then, with `python3`, `hyperfine`, and `npm` available

```sh
npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh
```

## Promptfoo compatibility (v0.1.0)

pruf reads the same `promptfooconfig.yaml`. What works today

| Area | Supported in v0.1.0 |
| --- | --- |
| Config fields | `description`, `prompts`, `providers`, `tests`, `defaultTest`, `disableDefaultAsserts` |
| Test loading | `file://` loader for `.txt`, `.json`, `.jsonl`, `.csv` |
| Templating | minijinja with a custom `dump` filter |
| Providers | `openai:chat:*` (custom `apiBaseUrl`/`apiKeyEnvar`), `anthropic:messages:*`, `ollama:*` |
| Assertions | `equals`, `contains`, `icontains`, `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`, `latency`, `cost`, generic `not-*` wrapper, `llm-rubric` |
| Outputs | terminal table, JSON, JUnit XML, single-file HTML report |

Unknown config keys are not silently ignored. pruf emits a warning diagnostic for each unsupported field. `pruf view <report>` prints the path of the HTML report, converting a JSON report if needed.

Deferred to v0.2 and later: red-teaming, a live Web UI server, an embedded JS/Python runtime, and remote dataset loaders such as Google Sheets. The full plan lives in [ROADMAP.md](ROADMAP.md).

## Architecture

- Pure Rust workspace with a thin CLI over a pure evaluation library (`pruf-core` has no CLI dependencies)
- TLS via `rustls`, never OpenSSL or native-tls
- Embedded cache via `redb` keyed with `blake3`, no SQLite
- All HTTP tests run hermetically against `wiremock` mock servers
- Zero `.unwrap()`/`.expect()` in non-test `pruf-core` code, errors are structured `thiserror` + `miette` diagnostics
- `unsafe` is forbidden workspace-wide by lint

## CI and exit codes

CI runs on every push via [GitHub Actions](https://github.com/codercor/pruf/actions/workflows/ci.yml). There is also a ready-made composite action in [action.yml](action.yml) and an example workflow in [examples/ci-github-actions](examples/ci-github-actions).

`pruf eval` exit codes

| Code | Meaning |
| --- | --- |
| 0 | all assertions passed |
| 1 | at least one test failed |
| 2 | job errors (or a runtime error) |

## Project links

- [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute
- [SECURITY.md](SECURITY.md) for reporting vulnerabilities
- [ROADMAP.md](ROADMAP.md) for the release plan
- [CHANGELOG.md](CHANGELOG.md) for release history

## License

[MIT](LICENSE)
