# pruf

[![CI](https://github.com/codercor/pruf/actions/workflows/ci.yml/badge.svg)](https://github.com/codercor/pruf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org)
[![Zero Node.js](https://img.shields.io/badge/zero-Node.js-success.svg)](https://github.com/codercor/pruf)

**pruf** is a drop-in Rust evaluation engine for your existing `promptfooconfig.yaml`. Point it at the same config you already run with promptfoo and get a table, reports, and a CI exit code from a single 19.8 MiB static binary with no Node.js runtime, no SQLite, and no OpenSSL.

Why: prompt evaluation in CI should not pull a ~224 MiB Node process per invocation. pruf parses promptfoo configs, renders prompts with minijinja, runs the provider x prompt x test matrix in parallel, and gates your pipeline on the result.

## Quickstart

If you have [Ollama](https://ollama.com) running locally, this takes about 30 seconds and needs no API key.

```sh
ollama pull qwen3-vl:2b
git clone https://github.com/codercor/pruf.git
cd pruf
cargo install --locked --path crates/pruf-cli
cd examples/quickstart
pruf eval
```

The whole drop-in config, from `examples/quickstart/promptfooconfig.yaml`:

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

Actual output from that run against local Ollama:

```
+-------------------------+--------+------------+--------+-------+--------------+--------+------------+--------+
| provider                | prompt | test       | status | score | latency (ms) | tokens | cost (usd) | cached |
+==============================================================================================================+
| ollama:chat:qwen3-vl:2b | 0      | blue sky   | PASS   | 1.00  | 6379         | 403    | 0.000000   | no     |
|-------------------------|--------+------------+--------+-------+--------------+--------+------------+--------|
| ollama:chat:qwen3-vl:2b | 0      | cold fire  | PASS   | 1.00  | 8160         | 229    | 0.000000   | no     |
|-------------------------|--------+------------+--------+-------+--------------+--------+------------+--------|
| ollama:chat:qwen3-vl:2b | 0      | honey bees | PASS   | 1.00  | 2916         | 323    | 0.000000   | no     |
+-------------------------+--------+------------+--------+-------+--------------+--------+------------+--------+
3 passed, 0 failed, 0 errors out of 3 (100.0%) | 0 cached | 955 tokens | avg 5818 ms/job | cost $0.000000
```

![quickstart](docs/quickstart.png)

More examples: [examples/](examples/) covers the quickstart and a GitHub Actions CI setup.

## Installation

**From a checkout** (the crate is not yet on crates.io):

```sh
git clone https://github.com/codercor/pruf.git
cargo install --locked --path pruf/crates/pruf-cli
```

**After publication:**

```sh
# Homebrew tap
brew install codercor/tap/pruf

# GitHub release installer
curl -fsSL https://raw.githubusercontent.com/codercor/pruf/main/pruf-cli-installer.sh | sh

# Python runners (PyPI package name is pruf-eval, both expose the `pruf` command)
uvx --from pruf-eval pruf eval
pipx install pruf-eval

# npm (package name is pruf-eval, no Node dependency at runtime)
npx --yes --package=pruf-eval -- pruf eval
```

Note: the `pruf` name on PyPI and npm belongs to other projects, so both ecosystems publish under `pruf-eval`.

## Benchmark

Measured on macOS 27.2.1, Apple M4 Pro, 24 GiB, arm64, Rust 1.100.1 release build of pruf 0.1.0, versus promptfoo 0.128.0 fetched from npm and run directly on Node 26.7.0. Timings are hyperfine 2.0.0 means over fresh processes with a warm filesystem. The eval benchmark uses a 100-case config against a loopback OpenAI-compatible mock server with `--no-cache -j 16` (promptfoo also `--no-write`). See the footnote for the throughput row.

| Measurement | pruf 0.1.0 | promptfoo 0.128.0 |
| --- | --- | --- |
| `--version` startup, warm filesystem (mean) | 4.6 ms | 708.5 ms |
| 100-case loopback eval, `-j 16 --no-cache` (mean, 5 runs) | 9.210 s | 1.072 s |
| Peak RSS, single 100-case eval | 13.4 MiB | 263.4 MiB |
| Distributable size | 19.8 MiB binary | npm package tree |

Footnote: promptfoo finishes the mock eval faster because pruf deliberately rate-limits each provider to 10 requests per second with an initial burst even at `-j 16`, trading mock-benchmark throughput for predictable load on real providers. The 100-case eval therefore measures pruf's rate limiter floor, not its request capacity.

Reproduce:

```sh
cargo build --release --locked
npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh
```

## Promptfoo compatibility (v0.1.0)

pruf reads the same `promptfooconfig.yaml`. What works today:

| Area | Supported in v0.1.0 |
| --- | --- |
| Config fields | `description`, `prompts`, `providers`, `tests`, `defaultTest`, `disableDefaultAsserts` |
| Test loading | `file://` loader for `.txt`, `.json`, `.jsonl`, `.csv` |
| Templating | minijinja with a custom `dump` filter |
| Providers | `openai:chat:*` (custom `apiBaseUrl`/`apiKeyEnvar`), `anthropic:messages:*`, `ollama:*` |
| Assertions | `equals`, `contains`, `icontains`, `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`, `latency`, `cost`, generic `not-*` wrapper, `llm-rubric` |
| Outputs | terminal table, JSON, JUnit XML, single-file HTML report (`pruf view`) |

Unknown config keys are not silently ignored. pruf emits a warning diagnostic for each unsupported field.

Deferred to v0.2 and later: red-teaming, a live Web UI server, an embedded JS/Python runtime, and remote dataset loaders such as Google Sheets.

## Architecture

- Pure Rust workspace with a thin CLI over a pure evaluation library (`pruf-core` has no CLI dependencies)
- TLS via `rustls`, never OpenSSL or native-tls
- Embedded cache via `redb` keyed with `blake3`, no SQLite
- All HTTP tests run hermetically against `wiremock` mock servers
- Zero `.unwrap()`/`.expect()` in non-test `pruf-core` code, errors are structured `thiserror` + `miette` diagnostics
- `unsafe` is forbidden workspace-wide by lint

## CI and exit codes

CI runs on every push: [GitHub Actions](https://github.com/codercor/pruf/actions/workflows/ci.yml). There is also a ready-made composite action in [action.yml](action.yml) and an example workflow in [examples/ci-github-actions](examples/ci-github-actions).

`pruf eval` exit codes:

| Code | Meaning |
| --- | --- |
| 0 | all assertions passed |
| 1 | at least one test failed |
| 2 | job errors (or a runtime error) |

## License

[MIT](LICENSE)
