# pruf v0.1.0 Launch Kit

Ready-to-post drafts. Every number comes from measurements on this machine (macOS 27.2.1, Apple M4 Pro, 24 GiB, arm64, Rust 1.100.1, Node 26.7.0, pruf 0.1.0 release build, promptfoo 0.128.0 via npm, hyperfine 2.0.0). The loopback eval numbers come from `scripts/bench-hyperfine.sh`, which points both tools at a mock OpenAI-compatible server on 127.0.0.1.

## Show HN

**Title:** Show HN: Pruf – a Rust binary that runs your promptfooconfig.yaml evals

**Link:** `https://github.com/codercor/pruf`

**First comment:**

pruf runs a supported subset of promptfooconfig.yaml (prompts, providers, tests, defaultTest, `file://` datasets for .txt/.json/.jsonl/.csv) as a single 19.8 MiB release build on macOS arm64. The provider x prompt x test matrix runs in parallel with `-j`, each provider is rate limited to 10 requests per second with an initial burst, retries use exponential backoff, and an on-disk cache (blake3 + redb) skips unchanged cells on repeat runs. Output is a terminal table plus JSON, JUnit XML or a single-file HTML report, with a non-zero exit code on failure.

The quickest way to see it work is the local quickstart, which needs a running Ollama.

    cd examples/quickstart
    pruf eval -c promptfooconfig.yaml -o report.html

Providers are `openai:chat:*` (with custom `apiBaseUrl`/`apiKeyEnvar`), `anthropic:messages:*` and `ollama:*`. The assertion subset is equals, contains, icontains, contains-any, contains-all, regex, is-json, json-schema, latency, cost, llm-rubric, and a `not-` prefix that negates any of them.

Measured against promptfoo 0.128.0 with hyperfine. Fresh process startup on a warm filesystem: 4.6 ms vs 708.5 ms. A 100-case eval against a loopback mock with `-j 16 --no-cache`, 5 runs: 9.210 s vs 1.072 s, because pruf's per-provider rate limit binds throughput even at high `-j`. Peak RSS for that eval: 13.4 MiB vs 263.4 MiB. Reproduce with `cargo build --release --locked`, then `npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh`.

I would like feedback on the assertion subset — which promptfoo assertions do you rely on in CI that are missing here, and are there config fields you would refuse to migrate without?

## r/rust

**Title:** pruf 0.1.0 — single-binary LLM evals with bounded concurrency, an embedded cache and hermetic tests

**Body:**

pruf 0.1.0 is a Rust CLI that runs a subset of promptfooconfig.yaml (prompts, providers, tests, defaultTest, `file://` datasets) in one 19.8 MiB release build on macOS arm64.

The parts that may interest this sub are the internals. Concurrency is a tokio matrix over provider x prompt x test, bounded by a governor rate limiter at 10 requests per second per provider with an initial burst, so `-j 16` raises parallelism against the quota rather than unbounded request pressure. Failures retry through backon with exponential backoff on 429/5xx/timeouts. The cache hashes each request with blake3 into a redb store, so a rerun after a prompt tweak only re-calls the cells that changed, and `--no-cache` forces fresh calls.

Every HTTP test runs against wiremock, asserting exact request shape and response parsing, so `cargo test` makes zero network calls. The workspace forbids `unsafe`, the core library contains no `unwrap` or `expect` outside tests, and HTTP uses reqwest with rustls.

Measured with hyperfine against promptfoo 0.128.0. Startup: 4.6 ms vs 708.5 ms. 100-case loopback eval, `-j 16 --no-cache`, 5 runs: 9.210 s vs 1.072 s, accounted for by the per-provider rate limit. Peak RSS: 13.4 MiB vs 263.4 MiB. Repro is `cargo build --release --locked` then `npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh`.

Repo: https://github.com/codercor/pruf (MIT). PRs welcome on the provider and assertion modules.

## r/LocalLLaMA

**Title:** promptfoo-style evals against a local Ollama model with one small binary

**Body:**

pruf reads a subset of promptfooconfig.yaml and runs the eval matrix in a 19.8 MiB release build on macOS arm64, with no services besides Ollama. The quickstart evaluates qwen3-vl:2b on three yes/no questions.

    git clone https://github.com/codercor/pruf
    cd pruf/examples/quickstart
    ollama pull qwen3-vl:2b
    pruf eval -c promptfooconfig.yaml -o report.html

On an M4 Pro this passed 3/3 with an average of 5818 ms per job, 955 tokens total and $0.000000 in cost. The terminal prints a pass/fail table, `report.html` is a single self-contained file that opens offline, and the exit code is non-zero when any assertion fails, so the same config works as a gate.

To see a failure, edit `tests.csv` and set an `__expected` cell to the wrong word, then rerun. The per-case `equals` assertion fails on the exact-match column, the table marks that case FAIL, and the process exits non-zero.

Each test case's request is cached on disk (blake3 + redb), so editing only one CSV row re-calls just that case. Use `--no-cache` for a full fresh run, and `OLLAMA_BASE_URL` to point at an Ollama instance on another machine. Peak RSS during a 100-case eval was 13.4 MiB, with each provider rate limited to 10 requests per second.

Repo: https://github.com/codercor/pruf

## X thread

Each post is under 280 characters.

**Post 1:**

https://github.com/codercor/pruf — pruf 0.1.0 runs promptfooconfig.yaml evals in a 19.8 MiB release build on macOS arm64. Parallel matrix, per-provider rate limiting, on-disk cache, JSON, JUnit and HTML reports, CI exit codes.

**Post 2:**

Startup measured with hyperfine: 4.6 ms for pruf vs 708.5 ms for promptfoo on the same machine. Peak RSS during a 100-case eval: 13.4 MiB vs 263.4 MiB.

**Post 3:**

100-case eval against a loopback mock, -j 16, --no-cache, 5 runs: pruf 9.210 s, promptfoo 1.072 s. pruf bounds each provider to 10 requests per second with an initial burst, which binds throughput before the -j flag does.

**Post 4:**

Assertions cover equals, contains, regex, is-json, json-schema, llm-rubric and a not- wrapper for the rest. Unknown YAML keys produce a warning instead of a silent drop, so config drift is visible on the first run.

## GitHub repository metadata

**Description:**

Rust engine for promptfooconfig.yaml evals. Parallel matrix, per-provider rate limiting, embedded cache, OpenAI, Anthropic and Ollama providers, CI exit codes.

**Tagline:**

Runs promptfooconfig.yaml evals in a single Rust binary.

**Topics:**

llm evaluation rust cli testing ollama openai anthropic promptfoo
