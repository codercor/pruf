# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0] - Unreleased

First public release. `pruf` is a zero-Node.js, single-binary Rust drop-in
LLM evaluation engine for `promptfooconfig.yaml`.

### Added

- `promptfooconfig.yaml` parsing: `description`, `prompts`, `providers`,
  `tests`, `defaultTest`, `disableDefaultAsserts`, with `miette` warnings for
  unsupported YAML fields (nothing is silently dropped).
- `file://` resource loader for `.txt`, `.json`, `.jsonl`, and `.csv` inputs,
  resolved relative to the config file.
- Prompt rendering with `minijinja`, including a Nunjucks-compatible `dump`
  filter (compact JSON, optional indent argument).
- `Provider x Prompt x Test` evaluation matrix with parallel jobs (`-j`),
  `governor` rate limiting, and `backon` exponential retry on transient
  errors (429/5xx/timeout).
- Providers: `openai:chat:*` (with custom `apiBaseUrl` / `apiKeyEnvar`),
  `anthropic:messages:*`, and `ollama:*`.
- Embedded response cache keyed with `blake3` and stored in `redb`
  (`pruf eval --no-cache` to bypass; `pruf cache stats` / `pruf cache clear`
  to inspect it).
- Deterministic assertions: `equals`, `contains`, `icontains`,
  `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`,
  `latency`, `cost`, plus the generic `not-*` negation wrapper.
- `llm-rubric` model-graded assertion.
- Outputs: terminal summary table, JSON, JUnit XML, and a single-file static
  HTML report (`pruf view`).
- CI-friendly exit codes: 0 on passing assertions, non-zero on failures or
  errors (`--fail-on-error` to surface the first job error).

[0.1.0]: https://github.com/codercor/pruf/releases/tag/v0.1.0
