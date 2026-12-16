# ARCHITECTURE.md — `pruf` System Architecture (v0.1.0)

## 1. High-Level Data Flow

```text
promptfooconfig.yaml
        │
        ▼
┌─────────────────────────────────┐
│ 1. Config Loader (yaml_serde)   │ ──▶ Unknown YAML keys ──▶ Vec<UnsupportedFieldWarning> (miette)
│    + file:// resolver           │     (.txt, .json, .jsonl, .csv relative to config dir)
│    + defaultTest merger         │     (respects disableDefaultAsserts)
└───────────────┬─────────────────┘
                ▼
┌─────────────────────────────────┐
│ 2. Template Engine (minijinja)  │ ──▶ Renders prompts & assertion values with test vars
│    + custom `dump` filter       │     (Nunjucks compatibility layer)
└───────────────┬─────────────────┘
                ▼
┌─────────────────────────────────┐
│ 3. Matrix Planner               │ ──▶ Cartesian product: Providers × Prompts × Tests
│    Vec<EvalJob>                 │     Deterministic job index & stable ordering
└───────────────┬─────────────────┘
                ▼
┌─────────────────────────────────┐
│ 4. Concurrent Runner (tokio)    │
│  ├─ Semaphore (-j concurrency)  │
│  ├─ redb + blake3 cache lookup  │ ──▶ Cache Hit: bypass HTTP, mark cached=true
│  ├─ governor per-provider RL    │
│  ├─ backon exponential retry    │ ──▶ Transient 429/5xx/network errors only
│  └─ Provider::call() (reqwest)  │     openai:chat:* | anthropic:messages:* | ollama:*
└───────────────┬─────────────────┘
                ▼
┌─────────────────────────────────┐
│ 5. Assertion Engine             │
│  ├─ Generic `not-*` wrapper     │
│  ├─ Deterministic assertions    │     equals, contains, icontains, contains-any, contains-all,
│  │                              │     regex, is-json, json-schema, latency, cost
│  └─ llm-rubric grader           │     Uses configured judge provider (cached via redb)
└───────────────┬─────────────────┘
                ▼
┌─────────────────────────────────┐
│ 6. Bounded Progress & Reporters │
│  ├─ tokio::sync::mpsc channel   │ ──▶ Live indicatif progress bar in pruf-cli
│  ├─ Terminal (comfy-table/owo)  │
│  ├─ JSON / JUnit XML            │
│  └─ Single-file Static HTML     │ ──▶ Opened via `pruf view`
└───────────────┬─────────────────┘
                ▼
         CI Exit Code Gate
   (0 = all pass, 1 = eval fail, 2 = config/runtime error)
```

---

## 2. Module & Directory Layout

```text
pruf/
├── Cargo.toml                  # Workspace root + pinned dependency versions
├── AGENTS.md                   # Constitution, hard stops, Codex+GLM orchestration protocol
├── ARCHITECTURE.md             # This document
├── ROADMAP.md                  # 4-week atomic tickets + v0.1.0 release checklist
├── CRATES_CHEATSHEET.md        # Verified API snippets for exact pinned crate versions
├── orca.yaml                   # Orca worktree setup config
├── scripts/
│   ├── orca-worktree-setup.sh  # Worktree bootstrap script
│   └── bench-hyperfine.sh      # Hyperfine + peak RSS benchmark harness (M4-T4)
└── crates/
    ├── pruf-core/              # Pure library crate (ZERO CLI/UI dependencies)
    │   └── src/
    │       ├── lib.rs          # Public re-exports & high-level EvalEngine facade
    │       ├── error.rs        # PrufError (thiserror + miette) & UnsupportedFieldWarning
    │       ├── config/
    │       │   ├── mod.rs      # PromptfooConfig root + load_config()
    │       │   ├── schema.rs   # Polymorphic #[serde(untagged)] YAML types
    │       │   ├── file_loader.rs  # file:// loader (.txt, .json, .jsonl, .csv)
    │       │   └── resolve.rs  # defaultTest merging & disableDefaultAsserts resolution
    │       ├── template/
    │       │   └── mod.rs      # MiniJinja Environment + `dump` filter + chat message rendering
    │       ├── cache/
    │       │   └── mod.rs      # blake3 key hashing + redb persistent table
    │       ├── provider/
    │       │   ├── mod.rs      # Provider trait, ProviderRequest/Response, Registry
    │       │   ├── middleware.rs   # governor rate-limiter + backon retry wrapper
    │       │   ├── openai.rs   # openai:chat:* + custom apiBaseUrl / apiKeyEnvar
    │       │   ├── anthropic.rs# anthropic:messages:*
    │       │   └── ollama.rs   # ollama:* (local HTTP)
    │       ├── assertion/
    │       │   ├── mod.rs      # AssertionResult, evaluate_assertion(), `not-*` negation wrapper
    │       │   ├── deterministic.rs # equals, contains*, regex, latency, cost
    │       │   ├── json.rs     # is-json, json-schema
    │       │   └── rubric.rs   # llm-rubric judge prompt & JSON score parser
    │       ├── runner/
    │       │   └── mod.rs      # Matrix planner + bounded concurrency executor + summary stats
    │       └── report/
    │           ├── mod.rs      # EvalReport model + writer dispatch
    │           ├── json.rs     # Promptfoo-compatible JSON summary export
    │           ├── junit.rs    # JUnit XML serializer for CI systems
    │           └── html.rs     # Single-file static HTML generator (inline CSS + JS)
    └── pruf-cli/               # Thin CLI binary crate (`pruf`)
        └── src/
            ├── main.rs         # clap entrypoint + tracing init + exit-code mapping
            ├── eval_cmd.rs     # `pruf eval` execution, indicatif progress, comfy-table output
            ├── view_cmd.rs     # `pruf view` static HTML generation / browser open
            └── cache_cmd.rs    # `pruf cache clear|stats`
```

---

## 3. Concurrency & Backpressure Model

1. **Bounded Job Parallelism (`-j` / `--concurrency`):**
   - Controlled by `Arc<tokio::sync::Semaphore>` initialized with `concurrency` permits (default: `4` or `max(1, num_cpus)`).
   - Matrix jobs are spawned onto the Tokio multi-thread runtime, each acquiring a semaphore permit *before* executing provider HTTP calls.
2. **Per-Provider Rate Limiting (`governor`):**
   - Each provider ID (or shared rate-limit bucket) owns an `Arc<governor::DefaultDirectRateLimiter>`.
   - Before every live HTTP request (skipped on `redb` cache hits), the task awaits `limiter.until_ready().await`.
3. **Bounded Retry (`backon`):**
   - Wraps the provider HTTP call with `ExponentialBuilder` (jitter enabled, configurable max retries, default `3`).
   - Retry predicate ONLY retries transient errors: HTTP `429`, `500`, `502`, `503`, `504`, and transport timeouts/connection resets. Non-retryable `400`/`401`/`403`/`404` fail fast.
4. **Streaming Progress Channel:**
   - Runner sends `EvalEvent::{JobStarted, JobCompleted, Warning}` over a bounded `tokio::sync::mpsc::channel(concurrency * 4)` to the caller (`pruf-cli`), keeping memory O(concurrency) for in-flight work while collecting ordered `Vec<EvalRow>` for final reports.
5. **Embedded Cache Concurrency (`redb`):**
   - `redb::Database` is opened once per run and wrapped in `Arc<CacheStore>`.
   - Reads use lightweight concurrent read transactions; writes run inside `tokio::task::spawn_blocking` to avoid stalling async worker threads on disk fsync.
   - Cache key = `blake3::hash(canonical_json(provider_id, model, rendered_prompt, temperature, extra_config))`.

---

## 4. Polymorphic YAML Schema Design (`#[serde(untagged)]`)

`promptfooconfig.yaml` allows shorthand strings and structured objects in the same fields. `pruf-core` models these explicitly with `#[serde(untagged)]` and captures unknown keys via `#[serde(flatten)]`:

```rust
use std::collections::BTreeMap;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum PromptSpec {
    /// Inline template text or `file://path/to/prompt.txt`
    Inline(String),
    /// Structured prompt object `{ id?, label?, raw }`
    Object {
        id: Option<String>,
        label: Option<String>,
        raw: String,
        #[serde(flatten)]
        extra: BTreeMap<String, yaml_serde::Value>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ProviderSpec {
    /// e.g. `"openai:chat:gpt-4o-mini"` or `"ollama:llama3.2"`
    Id(String),
    /// Object form: `{ id: "openai:chat:...", label?, config?: { apiBaseUrl?, apiKeyEnvar?, ... } }`
    Object {
        id: String,
        label: Option<String>,
        #[serde(default)]
        config: ProviderConfig,
        #[serde(flatten)]
        extra: BTreeMap<String, yaml_serde::Value>,
    },
    /// Promptfoo shorthand map: `{ "openai:chat:gpt-4o-mini": { config: { ... } } }`
    Mapped(BTreeMap<String, ProviderMapBody>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum TestsSpec {
    /// Inline list of test cases (or nested `file://` strings inside the list)
    List(Vec<TestEntry>),
    /// Whole tests suite loaded from `file://tests.csv`, `.json`, `.jsonl`, or `.yaml`
    FileRef(String),
}
```

### Unknown Field Diagnostics (`miette`)
- Every top-level and nested config struct includes `#[serde(flatten)] pub extra: BTreeMap<String, yaml_serde::Value>`.
- After deserialization, a recursive validator walks all non-empty `extra` maps and produces `UnsupportedFieldWarning` entries with the exact dotted YAML path (e.g., `providers[0].config.unknownOption`), rendered via `miette` without aborting valid v0.1.0 execution.

### `file://` Loader Rules
- Paths starting with `file://` resolve relative to the parent directory of `promptfooconfig.yaml`.
- Supported extensions in v0.1.0:
  - `.txt`: raw UTF-8 prompt string.
  - `.json`: array of test cases, chat message array, or JSON schema object (depending on field context).
  - `.jsonl`: newline-delimited JSON test case objects (skipping blank lines).
  - `.csv`: header row defines `vars` columns; special columns `__expected` / `__description` map to assertion / description conventions.

---

## 5. Nunjucks → MiniJinja Compatibility Edge Cases

Promptfoo uses Nunjucks (Jinja2-derived). `minijinja` covers ~95% natively; `pruf` bridges the key remaining gaps explicitly in `crates/pruf-core/src/template/mod.rs`:

1. **Custom `dump` filter (`{{ var | dump }}`):**
   - Nunjucks' `dump` serializes any value to compact JSON (`serde_json::to_string(&value)`), with optional indentation `{{ var | dump(2) }}`. Registered explicitly via `env.add_filter("dump", dump_filter)`.
2. **Undefined variables:**
   - Default `minijinja::UndefinedBehavior::Lenient` (renders empty string, matching Nunjucks default) with optional strict mode flag if desired later.
3. **JSON/Chat prompt templates:**
   - When a prompt file/string parses as a JSON array of `{ role, content }` messages (or YAML list), render each `content` field independently through `minijinja` so JSON escaping inside variable values never breaks message framing.
4. **Nested JSON values in `vars`:**
   - Convert `yaml_serde::Value` → `serde_json::Value` → `minijinja::Value::from_serialize(...)` cleanly so booleans, arrays, and nested maps behave identically to Nunjucks.

---

## 6. `wiremock` Testing Strategy

Zero tests in `cargo test --workspace` may hit real external APIs:
- **Provider Unit Tests:** Spin up `wiremock::MockServer::start().await`, point `apiBaseUrl` / base URL to `server.uri()`, assert exact HTTP method, path, headers (`Authorization: Bearer ...`, `x-api-key`, `anthropic-version`), JSON request body, token/cost extraction, and error mapping.
- **Retry & Rate-Limit Tests:** Use `wiremock` `.up_to_n_times(2)` returning `429` or `503` followed by `200`, asserting `backon` retries and succeeds; assert `401` fails immediately with `expect(1)` request count.
- **Cache Hit Verification:** Run an eval twice against the same `wiremock` server with `.expect(1)` — the second run MUST read from `redb` and send `0` HTTP requests.
- **Rubric Judge Tests:** Mock the judge endpoint returning `{"pass": true, "score": 0.92, "reason": "..."}` and verify both pass/fail threshold evaluation and malformed-JSON error handling.
- **End-to-End CLI Tests:** Run `pruf` against a temporary fixture `promptfooconfig.yaml` pointed at a local `wiremock` URL, verifying JSON, JUnit XML, static HTML output, `miette` unsupported-field warnings, and CI exit codes (`0` vs `1`).

---

## 7. `hyperfine` Benchmark Harness Design

In `M4-T4`, add `scripts/bench-hyperfine.sh` comparing `pruf` (release build) vs Node.js `promptfoo`:
1. **Cold Startup Latency:**
   ```sh
   hyperfine --warmup 3 'target/release/pruf --version' 'promptfoo --version'
   ```
2. **100-Case Local Mock Eval Throughput:**
   - Spin up a local loopback HTTP mock server returning fixed OpenAI-compatible JSON with `0ms` delay.
   - Run 100 test cases × 1 prompt × 1 provider (`--no-cache`, `-j 16`):
   ```sh
   hyperfine --warmup 1 --runs 5 \
     'target/release/pruf eval -c bench/promptfooconfig.yaml --no-cache -j 16' \
     'promptfoo eval -c bench/promptfooconfig.yaml --no-cache -j 16'
   ```
3. **Peak RSS Memory:**
   - Capture macOS `/usr/bin/time -l` (`maximum resident set size`) or Linux `/usr/bin/time -v` for both binaries.
