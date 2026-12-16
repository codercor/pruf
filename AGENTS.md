# AGENTS.md — `pruf` Project Constitution & Multi-Model Orchestration Protocol

## 1. Project Identity & Scope Lock
- **Project:** `pruf` — zero-Node.js, single static binary, drop-in Rust LLM evaluation engine for `promptfooconfig.yaml`.
- **Target Audience:** AI/ML engineers, Python/TS teams, and DevOps/CI pipelines.
- **v0.1.0 Scope Lock (STRICT):**
  - **In Scope:** `promptfooconfig.yaml` parsing (`description`, `prompts`, `providers`, `tests`, `defaultTest`, `disableDefaultAsserts`, `file://` loader for `.txt`/`.json`/`.jsonl`/`.csv`), `minijinja` + custom `dump` filter, `Provider x Prompt x Test` parallel matrix (`-j`), `governor` rate limiting, `backon` retry, initial providers (`openai:chat:*` + custom `apiBaseUrl`/`apiKeyEnvar`, `anthropic:messages:*`, `ollama:*`), `blake3` + `redb` embedded cache, deterministic assertions (`equals`, `contains`, `icontains`, `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`, `latency`, `cost` + generic `not-*` wrapper), `llm-rubric`, terminal table + JSON + JUnit XML + single-file static HTML report (`pruf view`), CI exit-code gate, `miette` warnings for unsupported YAML fields.
  - **Out of Scope (v0.2+ — DO NOT IMPLEMENT):** Red-teaming, live Web UI server, embedded JS/Python runtime, Google Sheets / remote dataset loaders.

## 2. Workspace Boundaries
- `crates/pruf-core`: Pure evaluation library. **MUST NEVER** depend on `clap`, `indicatif`, `comfy-table`, `owo-colors`, or any terminal/CLI UI crate.
- `crates/pruf-cli`: Thin CLI binary (`pruf`). Owns argument parsing, `indicatif` progress bars, `comfy-table` / `owo-colors` terminal formatting, and exit-code mapping. Delegates all business logic to `pruf-core`.

## 3. Mandatory Crate Policy & Hard Bans
Only use crates declared in the root `Cargo.toml` workspace:
- **YAML:** `yaml_serde` (or `serde-saphyr`). **FORBIDDEN:** `serde_yaml`, `serde_yml`.
- **HTTP / TLS:** `reqwest` with `default-features = false` and `rustls`. **FORBIDDEN:** `openssl`, `native-tls`.
- **Embedded Cache:** `redb` + `blake3`. **FORBIDDEN:** `rusqlite`, `sqlx`, SQLite.
- **Templating:** `minijinja`.
- **Async & Resilience:** `tokio`, `governor`, `backon`.
- **Assertions & Diagnostics:** `regex`, `jsonschema`, `strsim`, `thiserror`, `miette`, `tracing`.
- **CLI UI (`pruf-cli` ONLY):** `clap` (`derive`), `indicatif`, `comfy-table`, `owo-colors`.
- **HTTP Testing:** `wiremock` (`dev-dependencies`).

Before calling any crate API, consult `CRATES_CHEATSHEET.md` — it contains verified snippets matching the exact versions locked in `Cargo.toml` / `Cargo.lock`.

## 4. Engineering Rules (Strictly Binding)
1. **No panics in library code:** `.unwrap()` and `.expect()` are **FORBIDDEN** in non-test `crates/pruf-core` code. Always return structured `Result<T, PrufError>` (`thiserror` + `miette`).
2. **Hermetic HTTP tests:** Every HTTP test (providers, retries, rate limits, `llm-rubric`, cache hit verification) **MUST** use `wiremock`. Zero real external network calls in `cargo test`.
3. **No silent YAML drops:** Never silently ignore unknown YAML keys. Capture unsupported fields via `#[serde(flatten)]` and emit `miette` warning diagnostics.
4. **No plaintext secrets:** Never commit or hardcode API keys in code, configs, fixtures, or Orca specs. Always reference environment variable names (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, or custom `apiKeyEnvar`).
5. **No `unsafe`:** Workspace lint sets `unsafe_code = "forbid"`.

## 5. Hard Stop & Anti-Loop Safeguards
1. **One Task Per Turn — Then STOP:** Execute only the single assigned ticket from `ROADMAP.md`. Once tests and clippy are green, report completion and stop.
2. **Zero Scope Creep:** Never refactor unrelated files, rename unrelated modules, or add speculative future abstractions.
3. **3-Strike Circuit Breaker:** If a compile, borrow-checker, clippy, or test failure is not resolved within **3 distinct attempts**, STOP immediately, revert broken edits (`git checkout -- <files>`), and report the exact failure in `<= 5` lines.
4. **File & Crate Discipline:** If a ticket requires touching more than **8 files** or adding a crate not listed in Section 3, STOP and ask for Architect/owner approval first.
5. **v0.1.0 Freeze Line:** Once the final `M4` ticket in `ROADMAP.md` is checked off and all verification gates pass, freeze feature development immediately.

## 6. Multi-Model Orchestration Protocol (Orca: Codex Astra 6.3 + OpenCode GLM)

This repository is built using a strict 2-role Orca orchestration loop:

### Role A — Architect, Orchestrator & Reviewer: Codex (`gpt-6.3-astra`)
- Owns `ARCHITECTURE.md`, `ROADMAP.md`, public types/traits/signatures, test design, and git integration.
- Breaks each milestone into atomic tickets touching **2–3 files** (with non-overlapping file ownership when running parallel waves).
- **Contract-First Handoff:** Before dispatching a GLM worker on a ticket:
  1. Writes the module scaffolding (`struct`, `enum`, `trait`, public function signatures with `todo!()` bodies) and comprehensive **failing** `wiremock` / unit tests.
  2. Commits the scaffold on `main` (or the ticket's base branch) and dispatches a GLM worker via Orca (`--agent opencode`) with an explicit self-contained spec file.
- **Parallel Wave Dispatch:** May launch up to **3–4 concurrent `opencode` workers** in ONE shell command on strictly **disjoint files** (e.g., `M2-T3` OpenAI, `M2-T4` Anthropic, `M2-T5` Ollama in parallel once `M2-T2` provider trait is merged).
- **Review & Merge:** Audits every GLM diff for invariants (no `.unwrap()`, no banned crates, no tampered tests, no modified `Cargo.toml`), runs the full verification gate, merges to `main`, marks the ticket `- [x]` in `ROADMAP.md`, and proceeds to the next ticket/wave.
- **Escalation Handler:** If a GLM worker hits the 3-strike circuit breaker (e.g., tricky lifetime/borrow-checker or trait-object error), Codex takes over that specific fix directly or updates the signature cleanly.

### Role B — Coder Worker: GLM (`opencode` on Z.AI Coding Plan MAX)
- **Allowed:** Fill ONLY the `todo!()` bodies and private helper functions needed to make all provided tests pass cleanly with zero clippy warnings.
- **Forbidden:**
  - NEVER modify `Cargo.toml` or `Cargo.lock`.
  - NEVER alter public `struct`/`enum`/`trait`/fn signatures created by Codex.
  - NEVER weaken, skip (`#[ignore]`), or delete existing tests.
  - NEVER add `.unwrap()` / `.expect()` outside `#[cfg(test)]`.
- **Escalation:** After **3 failed compile/borrow-checker/test attempts**, STOP immediately and report the exact error + root cause via `worker_done` so Codex takes over.

### Verified Orca Launch Commands (This Host)
Load Orca's live orchestration guide (`orca skills get orchestration`) before dispatching workers.

1. **Spawn GLM (`opencode`) in a new child worktree** *(OMIT `--model` and `--effort` on `new-child` OpenCode launches; Orca boots OpenCode with its global Z.AI GLM Coding Plan MAX default)*:
   ```sh
   orca orchestration worker-start --environment local \
     --spec-file /tmp/pruf-spec-m1-t1.md \
     --worktree new-child --name m1-t1 \
     --agent opencode
   ```
   *(Pass `--model zai/glm-5.4` or `--model zai/glm-5.3` only when targeting an already-existing worktree.)*

2. **Spawn Codex Architect (`gpt-6.3-astra`)**:
   ```sh
   orca agent launch --agent codex --model gpt-6.3-astra --effort high \
     --worktree path:/Users/codercor/Documents/pruf \
     --prompt "<orchestration brief>" --json
   ```

## 7. Mandatory Verification Gate
Every ticket MUST pass all three commands with zero errors and zero warnings before merge:
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
