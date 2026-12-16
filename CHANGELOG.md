# Changelog

All notable changes to this project are documented in this file. The format
follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.0]

First public release. Run a subset of `promptfooconfig.yaml` with a single
Rust binary and no Node.js runtime.

### Added

- `promptfooconfig.yaml` parsing: `description`, `prompts`, `providers`,
  `tests`, `defaultTest`, `disableDefaultAsserts`, with `miette` warnings for
  unsupported YAML fields.
- `file://` resource loader for `.txt`, `.json`, `.jsonl`, and `.csv` inputs,
  resolved relative to the config file.
- Prompt rendering with `minijinja`, including a Nunjucks-compatible `dump`
  filter (compact JSON, optional indent argument).
- `Provider x Prompt x Test` evaluation matrix with parallel jobs (`-j`),
  opt-in `governor` rate limits via provider `config.rateLimitRps` or
  `pruf eval --rate-limit <RPS>`, and `backon` exponential retry on transient
  errors (429/5xx/timeout). There is no default requests-per-second cap.
- Providers: `openai:chat:*` (with custom `apiBaseUrl` / `apiKeyEnvar`),
  `anthropic:messages:*`, and `ollama:*`.
- Embedded response cache keyed with `blake3` and stored in `redb`
  (`pruf eval --no-cache` to bypass, `pruf cache stats` / `pruf cache clear`
  to inspect it).
- Deterministic assertions: `equals`, `contains`, `icontains`,
  `contains-any`, `contains-all`, `regex`, `is-json`, `json-schema`,
  `latency`, `cost`, plus the generic `not-*` negation wrapper.
- `llm-rubric` model-graded assertion.
- Outputs: terminal summary table, JSON, JUnit XML, and a single-file static
  HTML report (`pruf view`).
- CI-friendly exit codes: 0 on passing assertions, non-zero on failures or
  errors (`--fail-on-error` to surface the first job error).

### Performance

On an Apple M4 Pro, the [100-case loopback benchmark](README.md#benchmark)
averaged 19.9 ms for pruf and 1,009.5 ms for Promptfoo 0.128.0 with
`-j 16 --no-cache`. Mean `--version` startup was 3.4 ms vs 667.5 ms.
Peak eval RSS was 13.8 MiB vs 262.6 MiB. The macOS arm64 release binary
was 19.8 MiB (20,768,080 bytes).

[0.1.0]: https://github.com/codercor/pruf/releases/tag/v0.1.0
