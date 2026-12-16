# pruf

[![CI](https://github.com/codercor/pruf/actions/workflows/ci.yml/badge.svg)](https://github.com/codercor/pruf/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)
[![Zero Node.js](https://img.shields.io/badge/zero-Node.js-success.svg)](https://github.com/codercor/pruf)

**Run LLM evaluations from `promptfooconfig.yaml` with one Rust binary.** No Node.js required.

Keep your prompts and test cases in the repo. Run them against Ollama on your laptop or a hosted model in CI. Each run gives you a pass/fail exit code, and you can share the HTML report as a single file.

[Compatibility](#promptfoo-compatibility-v010) · [Install](#installation) · [Benchmarks](#benchmark) · [GitHub Action](#ci-and-exit-codes)

## 30-second quickstart

With [pruf installed](#installation), run this in a directory containing a [supported config](#promptfoo-compatibility-v010).

```sh
pruf eval -o report.html -o junit.xml
```

**Starting from scratch?** The [three-case example](examples/quickstart) needs a running [Ollama](https://ollama.com) and no API key. From the repository root, download the model once and run the example.

```sh
ollama pull qwen3-vl:2b
cd examples/quickstart
pruf eval --no-cache -o report.html -o junit.xml
```

The example's [prompt template](examples/quickstart/prompts/assistant.txt) receives a question from each [CSV row](examples/quickstart/tests.csv). The `__expected` column checks the exact answer.

<details>
<summary>See the example promptfooconfig.yaml</summary>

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

</details>

Our local Ollama run printed this summary.

```
3 passed, 0 failed, 0 errors out of 3 (100.0%) | 0 cached | 955 tokens | avg 5818 ms/job | cost $0.000000
```

Open `report.html` in a browser. Search for a prompt or expand a row to inspect the answer and each assertion, even offline.

![Offline pruf report with three passing Ollama cases, search and status filters](docs/quickstart.png)

## Installation

### Build from source with stable Rust

```sh
git clone https://github.com/codercor/pruf.git
cd pruf
cargo install --locked --path crates/pruf-cli
```

### Once v0.1.0 is published

Choose one route. On PyPI and npm, use **`pruf-eval`**. The name `pruf` belongs to unrelated packages on those registries.

```sh
# Homebrew tap
brew install codercor/tap/pruf

# GitHub release installer
curl -fsSL https://github.com/codercor/pruf/releases/download/v0.1.0/pruf-cli-installer.sh | sh

# Python, one-off or installed
uvx --from pruf-eval pruf eval
pip install pruf-eval

# npm uses Node.js to start the native binary
npx --yes --package=pruf-eval -- pruf eval
```

Windows x64 users can download the PowerShell installer from the [release page](https://github.com/codercor/pruf/releases/tag/v0.1.0).

## Benchmark

| Measurement | pruf 0.1.0 | promptfoo 0.128.0 |
| --- | --- | --- |
| `--version` startup, warm filesystem (mean) | 4.6 ms | 708.5 ms |
| 100-case loopback eval, `-j 16 --no-cache` (mean, 5 runs) | 9.210 s | 1.072 s |
| Peak RSS, single 100-case eval under `/usr/bin/time -l` | 13.4 MiB | 263.4 MiB |
| macOS arm64 release binary | 19.8 MiB (20,764,400 bytes) | — |

**Promptfoo finished the mock eval faster.** After an initial burst, pruf allows 10 requests per second per provider. `-j 16` sets the number of concurrent jobs and leaves that limit in place. The loopback server returns a fixed answer, so these timings exclude model inference.

Measured on an Apple M4 Pro with 24 GiB RAM, macOS 27.2.1 arm64, Rust 1.100.1 and Node.js 26.7.0. Hyperfine 2.0.0 launched fresh processes with a warm filesystem. Both CLIs used the same 100 cases and a local OpenAI-compatible endpoint. Promptfoo also used `--no-write` to skip result storage. Package installation time is excluded.

To [reproduce](scripts/bench-hyperfine.sh), install Hyperfine, Python 3 and npm, then run these commands from the repository root.

```sh
cargo build --release --locked
npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh
```

## Promptfoo compatibility (v0.1.0)

pruf supports the following subset of Promptfoo YAML. Check the warnings before using a migrated suite as a CI gate.

| Area | Supported in v0.1.0 |
| --- | --- |
| Config fields | `description`, `prompts`, `providers`, `tests`, `defaultTest`, `disableDefaultAsserts` |
| Local files | `file://` paths relative to the config, including `.txt` prompts and `.json`, `.jsonl`, `.csv` test data |
| Templating | minijinja with a custom `dump` filter |
| Providers | `openai:chat:*` (custom `apiBaseUrl`/`apiKeyEnvar`), `anthropic:messages:*`, `ollama:*` |
| Assertions | `equals`, `contains`, `icontains`, `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`, `latency`, `cost`, generic `not-*` wrapper, `llm-rubric` |
| Outputs | terminal table, JSON, JUnit XML, single-file HTML report |

pruf warns about unsupported YAML fields. `pruf view <report>` prints the path of the HTML report, converting a JSON report if needed.

**Deferred to v0.2 or later** are red teaming, a live web server, embedded JS/Python runtimes and remote datasets such as Google Sheets.

## Architecture

- A pure Rust evaluation library, `pruf-core`, handles the provider × prompt × test matrix. A thin CLI owns terminal output.
- Tokio bounds concurrency. Requests use `rustls` without OpenSSL. HTTP tests use `wiremock` on loopback.
- BLAKE3 keys index a local `redb` cache without SQLite. Use `--no-cache` to force fresh calls.
- Non-test core code contains zero `.unwrap()` or `.expect()` calls. Errors use `thiserror` and `miette`. Workspace lints forbid unsafe Rust.

## CI and exit codes

After the release, copy [eval.yml](examples/ci-github-actions/eval.yml) into `.github/workflows/`. The [composite Action](action.yml) verifies the release checksum, runs uncached on Linux or macOS and uploads JUnit and HTML reports even when assertions fail. Use trusted configs and review who can access the prompts and outputs in those artifacts.

| Code | Meaning |
| --- | --- |
| 0 | all assertions passed |
| 1 | at least one test failed |
| 2 | configuration, provider or runtime error |

## Project links

- [CONTRIBUTING.md](CONTRIBUTING.md) for how to contribute
- [SECURITY.md](SECURITY.md) for reporting vulnerabilities
- [ROADMAP.md](ROADMAP.md) for the release plan
- [CHANGELOG.md](CHANGELOG.md) for release history

## License

[MIT](LICENSE)
