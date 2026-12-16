# ROADMAP.md — `pruf` v0.1.0 Execution Plan (4 Weeks)

Each ticket is atomic (touches **<= 3 files**), has an explicit **Definition of Done (DoD)**, and passes a targeted verification command before merge.

> **Orchestration Rule:** Codex (`gpt-6.3-astra`) authors the types/traits/`todo!()` signatures + failing tests first; GLM (`opencode`) fills the `todo!()` bodies and turns tests green.

---

## Week 1 — Milestone 1: Config, `file://` Loader & MiniJinja Templating

- [ ] **M1-T1: Core Error Types & Unknown YAML Field Diagnostics (`thiserror` + `miette`)**
  - **Files:** `crates/pruf-core/src/error.rs`, `crates/pruf-core/src/lib.rs`
  - **DoD:** Define `PrufError` (Config, Io, Yaml, Template, Provider, Cache, Assertion, Report) with `thiserror` + `miette::Diagnostic`, plus `UnsupportedFieldWarning` with YAML dotted path and friendly `miette` help text. Unit tests verify formatting and diagnostic codes.
  - **Verification:** `cargo test -p pruf-core error`

- [ ] **M1-T2: Polymorphic `promptfooconfig.yaml` Schema & Unknown-Key Collector**
  - **Files:** `crates/pruf-core/src/config/mod.rs`, `crates/pruf-core/src/config/schema.rs`
  - **DoD:** Parse `description`, `prompts`, `providers`, `tests`, `defaultTest`, `disableDefaultAsserts` using `yaml_serde` and `#[serde(untagged)]` enums. Capture any unsupported keys at root/provider/prompt/test/assertion levels via `#[serde(flatten)]` and return `Vec<UnsupportedFieldWarning>`. Zero silently ignored fields.
  - **Verification:** `cargo test -p pruf-core config::schema`

- [ ] **M1-T3: `file://` Resource Loader (`.txt`, `.json`, `.jsonl`, `.csv`)**
  - **Files:** `crates/pruf-core/src/config/file_loader.rs`, `crates/pruf-core/src/config/mod.rs`
  - **DoD:** Resolve `file://` paths relative to the config file directory. Support `.txt` prompts, `.json` test arrays/schemas, `.jsonl` line-delimited tests, and `.csv` tables (mapping columns to `vars` and optional `__expected`/`__description`). Return clear `PrufError` on missing files or unsupported extensions.
  - **Verification:** `cargo test -p pruf-core config::file_loader`

- [ ] **M1-T4: `defaultTest` Inheritance & `disableDefaultAsserts` Resolution**
  - **Files:** `crates/pruf-core/src/config/resolve.rs`, `crates/pruf-core/src/config/mod.rs`
  - **DoD:** Normalize parsed config into a resolved `EvalPlanConfig`: merge `defaultTest.vars` (test-level overrides default), append `defaultTest.assert` unless `disableDefaultAsserts: true` (at root or test level), and normalize all `PromptSpec` / `ProviderSpec` variants.
  - **Verification:** `cargo test -p pruf-core config::resolve`

- [ ] **M1-T5: `minijinja` Template Engine + Custom `dump` Filter**
  - **Files:** `crates/pruf-core/src/template/mod.rs`, `crates/pruf-core/src/lib.rs`
  - **DoD:** Render string prompts and structured chat message arrays (`[{role, content}]`) using `minijinja`. Register Nunjucks-compatible `dump` filter (compact JSON and optional indent argument `dump(2)`). Cover nested vars, missing vars (lenient), and JSON escaping in unit tests.
  - **Verification:** `cargo test -p pruf-core template`

---

## Week 2 — Milestone 2: Embedded Cache, Resilience Middleware & LLM Providers

- [ ] **M2-T1: `blake3` Key Derivation & `redb` Persistent Cache**
  - **Files:** `crates/pruf-core/src/cache/mod.rs`, `crates/pruf-core/src/lib.rs`
  - **DoD:** Implement `CacheKey` hashed deterministically via `blake3` over canonical provider/model/prompt/params JSON. Implement `CacheStore` backed by `redb` (`get`, `put`, `clear`, `stats`) with `spawn_blocking` write safety and cache-bypass toggle. Unit tests verify persistence across reopen and key isolation.
  - **Verification:** `cargo test -p pruf-core cache`

- [ ] **M2-T2: `Provider` Trait + `governor` Rate Limiter & `backon` Retry Middleware**
  - **Files:** `crates/pruf-core/src/provider/mod.rs`, `crates/pruf-core/src/provider/middleware.rs`
  - **DoD:** Define async `Provider` trait, `ProviderRequest`, `ProviderResponse` (output text, prompt/completion/total tokens, latency_ms, estimated cost_usd), and `ResilientProvider` wrapper using `governor` rate limiting + `backon` exponential retry on transient errors (429/5xx/timeout) only. `wiremock` tests verify retry on 429/503 and fail-fast on 401.
  - **Verification:** `cargo test -p pruf-core provider::middleware`

- [ ] **M2-T3: OpenAI Chat Provider (`openai:chat:*` + Custom `apiBaseUrl` / `apiKeyEnvar`)**
  - **Files:** `crates/pruf-core/src/provider/openai.rs`, `crates/pruf-core/src/provider/mod.rs`
  - **DoD:** Implement OpenAI-compatible `/v1/chat/completions` provider using `reqwest` (`rustls`). Support custom `apiBaseUrl`, custom `apiKeyEnvar` (default `OPENAI_API_KEY`), temperature/max_tokens/response_format config, and token usage + cost estimation. Full `wiremock` tests for success, custom base URL, missing env var, and HTTP errors.
  - **Verification:** `cargo test -p pruf-core provider::openai`

- [ ] **M2-T4: Anthropic Messages Provider (`anthropic:messages:*`)**
  - **Files:** `crates/pruf-core/src/provider/anthropic.rs`, `crates/pruf-core/src/provider/mod.rs`
  - **DoD:** Implement `/v1/messages` provider with `x-api-key` (`ANTHROPIC_API_KEY` or custom `apiKeyEnvar`), `anthropic-version` header, system prompt extraction, text block concatenation, and token/cost accounting. Full `wiremock` tests.
  - **Verification:** `cargo test -p pruf-core provider::anthropic`

- [ ] **M2-T5: Ollama Provider (`ollama:*`) & Provider Registry Factory**
  - **Files:** `crates/pruf-core/src/provider/ollama.rs`, `crates/pruf-core/src/provider/mod.rs`
  - **DoD:** Implement `ollama:*` (`ollama:chat:<model>` and `ollama:<model>` via `/api/chat` with `stream: false`, configurable `OLLAMA_BASE_URL` / `apiBaseUrl`). Wire `ProviderRegistry::build()` dispatching OpenAI, Anthropic, and Ollama specs cleanly. Full `wiremock` tests.
  - **Verification:** `cargo test -p pruf-core provider::ollama`

---

## Week 3 — Milestone 3: Assertion Engine, `llm-rubric` & Parallel Matrix Runner

- [ ] **M3-T1: Deterministic String & Numeric Assertions**
  - **Files:** `crates/pruf-core/src/assertion/deterministic.rs`, `crates/pruf-core/src/assertion/mod.rs`
  - **DoD:** Implement `equals`, `contains`, `icontains`, `contains-any`, `contains-all`, `regex`, `latency` (threshold ms), and `cost` (threshold USD). Support template interpolation in expected values and weighted scoring. Comprehensive unit tests for pass/fail/edge cases.
  - **Verification:** `cargo test -p pruf-core assertion::deterministic`

- [ ] **M3-T2: JSON Assertions (`is-json`, `json-schema`) & Generic `not-*` Negation Wrapper**
  - **Files:** `crates/pruf-core/src/assertion/json.rs`, `crates/pruf-core/src/assertion/mod.rs`
  - **DoD:** Implement `is-json` (including optional markdown code-fence stripping if valid JSON inside) and `json-schema` using `jsonschema` (inline or `file://` schema). Implement generic `not-*` prefix interceptor in `evaluate_assertion()` inverting any assertion's pass/fail and score cleanly (`not-contains`, `not-equals`, `not-regex`, `not-is-json`, etc.).
  - **Verification:** `cargo test -p pruf-core assertion`

- [ ] **M3-T3: `llm-rubric` Grader Assertion**
  - **Files:** `crates/pruf-core/src/assertion/rubric.rs`, `crates/pruf-core/src/assertion/mod.rs`
  - **DoD:** Implement `llm-rubric` evaluation invoking a configured judge `Provider` (defaulting to OpenAI or assertion-level `provider` override), parsing structured `{ pass, score, reason }` JSON response, respecting `threshold`, and participating in `redb` caching. `wiremock` tests cover pass, fail, threshold boundary, and invalid judge output.
  - **Verification:** `cargo test -p pruf-core assertion::rubric`

- [ ] **M3-T4: `Provider x Prompt x Test` Parallel Matrix Runner**
  - **Files:** `crates/pruf-core/src/runner/mod.rs`, `crates/pruf-core/src/lib.rs`
  - **DoD:** Execute Cartesian matrix concurrently via `tokio::sync::Semaphore` (`-j`), emit `EvalEvent`s over a bounded `mpsc` channel, integrate `CacheStore`, evaluate all assertions (deterministic + `llm-rubric`), preserve deterministic output ordering, and compute aggregate pass rate, latency, token, and cost totals. `wiremock` integration test verifies concurrency, cache hit (0 extra HTTP calls), and failure isolation.
  - **Verification:** `cargo test -p pruf-core runner`

---

## Week 4 — Milestone 4: Reporters, Thin CLI, `pruf view` & Release Hardening

- [ ] **M4-T1: JSON & JUnit XML Report Serializers**
  - **Files:** `crates/pruf-core/src/report/mod.rs`, `crates/pruf-core/src/report/json.rs`, `crates/pruf-core/src/report/junit.rs`
  - **DoD:** Define `EvalReport` and implement clean JSON output plus valid JUnit XML (`<testsuites>`, `<testsuite>`, `<testcase>`, `<failure>`, XML escaping). Unit tests validate JSON round-trip and XML structure/escaping.
  - **Verification:** `cargo test -p pruf-core report`

- [ ] **M4-T2: Single-File Static HTML Report Generator**
  - **Files:** `crates/pruf-core/src/report/html.rs`, `crates/pruf-core/src/report/mod.rs`
  - **DoD:** Generate a completely self-contained, zero-CDN single-file `.html` report with embedded CSS/JS, summary KPI bar, provider×test matrix table, pass/fail filter, search box, and expandable prompt/output/assertion inspector (safely HTML/JSON-escaped against XSS). Unit tests verify escaping and structural markers.
  - **Verification:** `cargo test -p pruf-core report::html`

- [ ] **M4-T3: CLI `pruf eval` Subcommand, Terminal Table & CI Exit-Code Gate**
  - **Files:** `crates/pruf-cli/src/main.rs`, `crates/pruf-cli/src/eval_cmd.rs`
  - **DoD:** Wire `pruf eval` (`-c/--config`, `-j/--concurrency`, `-o/--output` supporting `.json`/`.xml`/`.html`, `--no-cache`, `--cache-path`, `--fail-on-error`). Render `miette` unsupported-field warnings, live `indicatif` progress bar, `comfy-table` + `owo-colors` summary table, and return exit code `0` (all passed), `1` (any assertion failed), or `2` (config/runtime error).
  - **Verification:** `cargo test --workspace`

- [ ] **M4-T4: CLI `pruf view` / `pruf cache`, E2E `wiremock` Test & `hyperfine` Benchmark Harness**
  - **Files:** `crates/pruf-cli/src/view_cmd.rs`, `crates/pruf-cli/src/cache_cmd.rs`, `scripts/bench-hyperfine.sh`
  - **DoD:** Implement `pruf view <report.json|report.html>` (converts JSON report to single-file HTML if needed and prints/opens path) and `pruf cache stats|clear`. Add an end-to-end integration test exercising `promptfooconfig.yaml` -> `wiremock` -> JSON/JUnit/HTML outputs + exit codes. Add executable `scripts/bench-hyperfine.sh`.
  - **Verification:** `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`

---

## v0.1.0 Distribution & Release Checklist (Post-Freeze)

- [ ] **Binary Releases (`cargo-dist`):** Configure `cargo-dist` in `Cargo.toml` for macOS (`aarch64`/`x86_64`), Linux (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`), and Windows (`x86_64-pc-windows-msvc`) static binaries + GitHub Releases + Homebrew tap + shell/PowerShell installers.
- [ ] **Python / `uvx` Distribution (`maturin` / PyPI):** Add thin `pyproject.toml` using `maturin` (`bindings = "bin"`) so Python/ML teams can run `uvx pruf eval` or `pip install pruf` with zero Node.js runtime.
- [ ] **Node / CI Drop-In (`npm` thin wrapper):** Publish minimal `pruf` npm package dispatching to platform-specific optionalDependencies prebuilt static binaries (`@pruf/darwin-arm64`, `@pruf/linux-x64-musl`, etc.) for `npx pruf eval`.
- [ ] **GitHub Action (`action.yml`):** Composite GitHub Action downloading the verified checksummed `pruf` release binary, running `pruf eval`, uploading JUnit XML + static HTML artifact, and enforcing the CI exit-code gate.
