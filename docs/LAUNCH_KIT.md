# pruf v0.1.0 Launch Kit

Ready-to-post drafts for the public launch. Every number below comes from real measurements on this machine (macOS 27.2.1, Apple M4 Pro, 24 GiB, arm64, Rust 1.100.1, Node 26.7.0, pruf 0.1.0 release build, promptfoo 0.128.0 via npm, hyperfine 2.0.0). The loopback eval numbers come from `scripts/bench-hyperfine.sh`, which points both tools at a mock OpenAI-compatible server on 127.0.0.1. Nothing here is inferred or projected.

---

## Show HN

**Title:**

```
Show HN: Pruf – a single Rust binary that runs your promptfooconfig.yaml
```

**Link:** `https://github.com/codercor/pruf`

**First comment:**

```
I built pruf because I wanted promptfoo-style evals in CI without a Node install. It parses the same promptfooconfig.yaml you already have (prompts, providers, tests, defaultTest, file:// datasets) and runs the provider x prompt x test matrix in parallel with an embedded cache.

Try it without installing anything:

    uvx --from pruf-eval pruf eval

or on npm, since pruf runs fine as a package there too:

    npx --yes --package=pruf-eval -- pruf eval

It speaks openai:chat:*, anthropic:messages:* and ollama:*. Assertions cover equals, contains, icontains, contains-any, contains-all, regex, is-json, json-schema, latency, cost, llm-rubric and a generic not-* wrapper. Output is a terminal table plus JSON, JUnit XML or a single-file HTML report. Non-zero exit on failure, so it works as a CI gate. It also warns on YAML fields it does not support instead of dropping them silently.

Numbers from my machine (M4 Pro, hyperfine, 5 runs). Fresh process startup, warm filesystem: pruf 4.6 ms vs promptfoo 708.5 ms. Peak RSS for a 100-case eval: 13.4 MiB vs 263.4 MiB. The release binary is 19.8 MiB. No Node, no runtime, one file.

I will be honest about where promptfoo wins. On a 100-case eval against a loopback mock with -j 16 and no cache, promptfoo finished in 1.072 s and pruf took 9.210 s. pruf caps every provider at 10 requests per second with an initial burst, even at -j 16, because I would rather be polite to real APIs than win a loopback benchmark. Retries are exponential backoff, rate limits are per provider. If you need raw local throughput above everything else, promptfoo is the better tool today.

The quickstart runs against local Ollama (qwen3-vl:2b, no API key) and passed 3/3 on my machine. Reproduce the benchmark yourself with cargo build --release --locked, then npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh.

v0.1.0 scope is intentionally narrow. No red teaming, no web UI, no remote datasets. Happy to answer questions about the config format or the rate limiting.
```

---

## r/rust

**Title:**

```
pruf 0.1.0 – a 20 MB single-binary LLM eval engine that reads promptfooconfig.yaml
```

**Body:**

```
I just released pruf, a Rust CLI that runs promptfoo-style LLM evaluations from a single static binary. I wrote it because my CI images were pulling in Node just to run promptfoo, and I wanted one file I could curl onto a box and run.

What it does:

- Parses promptfooconfig.yaml: prompts, providers, tests, defaultTest, disableDefaultAsserts, file:// loaders for .txt/.json/.jsonl/.csv
- Providers: openai:chat:* (with custom apiBaseUrl/apiKeyEnvar), anthropic:messages:*, ollama:*
- Jinja templates via minijinja with a dump filter
- Parallel provider x prompt x test matrix (-j), per-provider rate limiting with governor (10 req/s with an initial burst), retries with backon
- Deterministic assertions (equals, contains, icontains, contains-any, contains-all, regex, is-json, json-schema, latency, cost) plus llm-rubric and a not-* wrapper for any of them
- Embedded blake3 + redb cache so repeat runs are free
- Terminal table, JSON, JUnit XML, single-file HTML report, CI exit-code gate

Some implementation notes that might interest this sub: no unsafe (forbid at the workspace lint level), no unwrap or expect in the core library, reqwest with rustls only, and every HTTP test runs against wiremock so the test suite never touches the network. Unknown YAML keys produce miette warnings instead of being dropped silently.

Measured on my M4 Pro (hyperfine 2.0.0, 5 runs, release build):

- Startup: pruf 4.6 ms, promptfoo 708.5 ms
- Peak RSS during a 100-case eval: 13.4 MiB vs 263.4 MiB
- Binary size: 19.8 MiB
- 100-case loopback eval, -j 16, no cache: promptfoo 1.072 s, pruf 9.210 s. pruf rate limits each provider to 10 requests per second even at high concurrency. That is a deliberate tradeoff and the gap is real, so I am reporting it rather than hiding it.

You can try it without a Rust toolchain:

    uvx --from pruf-eval pruf eval

or:

    npx --yes --package=pruf-eval -- pruf eval

Repo: https://github.com/codercor/pruf (MIT). The quickstart example runs entirely on local Ollama, no API key needed. Happy to go deeper on any part of the design.
```

---

## r/LocalLLaMA

**Title:**

```
pruf – run promptfoo-style evals against your local Ollama models with one small binary
```

**Body:**

```
I have been testing local models the same way for a while: a promptfooconfig.yaml with a provider line, a few prompts and a CSV of test cases. The awkward part was that the tooling around it needed Node. I wrote pruf to do the same job with one 19.8 MiB Rust binary.

For local models the config is one line:

    providers:
      - id: ollama:chat:qwen3-vl:2b

Then tests come from a CSV, assertions run locally, and you get a pass/fail table in the terminal plus JSON, JUnit or a single-file HTML report. It exits non-zero on failure, so the same config doubles as a CI gate. The eval cache (redb) sits on disk, so re-running after a prompt tweak only re-calls what changed, and --no-cache forces fresh calls when you want them.

I ran the quickstart against Ollama with qwen3-vl:2b on my M4 Pro and it passed 3/3 (avg 5818 ms per job, 955 tokens total, $0.000000). The quickstart needs no API key, no cloud account and no Node install. If your Ollama is on another box, export OLLAMA_BASE_URL and the config does not change.

It also works with openai:chat:* and anthropic:messages:* providers, with a per-provider rate limit of 10 requests per second. That limit is deliberate. It keeps pruf polite when you point it at hosted APIs and at shared Ollama instances, at the cost of raw loopback throughput (measured: promptfoo finished a 100-case mock eval in 1.072 s, pruf in 9.210 s with -j 16). Peak memory for that run was 13.4 MiB.

Try it without installing anything:

    uvx --from pruf-eval pruf eval

or:

    npx --yes --package=pruf-eval -- pruf eval

Repo with the Ollama quickstart: https://github.com/codercor/pruf

The supported assertions are equals, contains, icontains, contains-any, contains-all, regex, is-json, json-schema, latency, cost, llm-rubric and any of those under a not- prefix. If your local setup needs a provider I did not cover, the provider format is documented in the repo and issues are open.
```

---

## X thread

Each post is under 280 characters.

**Post 1:**

```
I released pruf 0.1.0. One 19.8 MiB Rust binary that reads your existing promptfooconfig.yaml and runs LLM evals. Providers, prompts, tests, parallel matrix, cached repeats, JSON/JUnit/HTML reports, CI exit codes. No Node install required.
```

**Post 2:**

```
Try it without installing anything:

uvx --from pruf-eval pruf eval

or

npx --yes --package=pruf-eval -- pruf eval

Same tool, published to PyPI and npm as pruf-eval. Local Ollama providers need one config line and no API key.
```

**Post 3:**

```
Measured on an M4 Pro with hyperfine, 5 runs. Fresh process startup: pruf 4.6 ms, promptfoo 708.5 ms. Peak RSS on a 100-case eval: 13.4 MiB vs 263.4 MiB. Static binary, rustls, no runtime underneath.
```

**Post 4:**

```
The honest part. Same 100-case eval over loopback with -j 16 and no cache: promptfoo 1.072 s, pruf 9.210 s. pruf caps every provider at 10 requests per second even at high concurrency. I chose polite over fast for real APIs and I am reporting the cost openly.
```

**Post 5:**

```
Assertions: equals, contains, icontains, contains-any, contains-all, regex, is-json, json-schema, latency, cost, llm-rubric, plus a generic not- wrapper. Unknown YAML fields get a warning, not a silent drop. Repo: https://github.com/codercor/pruf
```

---

## GitHub repository metadata

**Description:**

```
Drop-in Rust engine for promptfooconfig.yaml. Single 19.8 MiB binary, OpenAI/Anthropic/Ollama providers, parallel eval matrix, embedded cache, deterministic assertions, CI exit codes.
```

**Tagline (one-liner for release notes and README header):**

```
Your promptfooconfig.yaml, one binary, zero Node.
```

**Topics:**

```
llm evaluation prompt-evaluation rust cli testing openai anthropic ollama promptfoo
```

---

## Fact sheet (do not drift from these)

- Repo: https://github.com/codercor/pruf (MIT, v0.1.0)
- Package name on PyPI and npm: `pruf-eval` (`uvx --from pruf-eval pruf eval`, `npx --yes --package=pruf-eval -- pruf eval`)
- Binary: `target/release/pruf`, 20,764,400 bytes = 19.8 MiB
- Startup (hyperfine, fresh process, warm filesystem): 4.6 ms vs 708.5 ms
- 100-case loopback eval, `-j 16 --no-cache` (promptfoo also `--no-write`), 5 runs: pruf 9.210 s, promptfoo 1.072 s. Cause: pruf limits each provider to 10 requests per second with an initial burst
- Peak RSS, single 100-case run under `/usr/bin/time -l`: 13.4 MiB vs 263.4 MiB
- Quickstart: Ollama qwen3-vl:2b, 3/3 passed, avg 5818 ms/job, 955 tokens, $0.000000
- Repro: `cargo build --release --locked` then `npx --yes --package=promptfoo@0.128.0 -- bash scripts/bench-hyperfine.sh`
- Environment: macOS 27.2.1, Apple M4 Pro 24 GiB arm64, Rust 1.100.1, Node 26.7.0, promptfoo 0.128.0, hyperfine 2.0.0
