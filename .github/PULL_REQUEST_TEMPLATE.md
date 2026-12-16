## Summary

<!-- One or two sentences: what this PR changes and why. -->

## Type of change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Breaking change (fix or feature that would cause existing behavior to change)
- [ ] Docs / tooling only (no product code)

## Scope check

- [ ] This change stays inside the v0.1.0 scope defined in `AGENTS.md` (no red-teaming, live Web UI, embedded JS/Python runtime, or remote dataset loaders).

## Checklist

- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes.
- [ ] `cargo test --workspace` passes.
- [ ] No new crate dependencies (`Cargo.toml` / `Cargo.lock` unchanged, unless pre-approved).
- [ ] No banned crates (`openssl`, `native-tls`, SQLite/`sqlx`, `serde_yaml`/`serde_yml`).
- [ ] No `.unwrap()` / `.expect()` outside `#[cfg(test)]` in `crates/pruf-core`.
- [ ] No secrets, API keys, or plaintext tokens added to code, configs, or fixtures.
- [ ] `crates/pruf-core` still has no CLI/UI dependencies (`clap`, `indicatif`, `comfy-table`, `owo-colors`).

## Notes for reviewers

<!-- Anything tricky: design tradeoffs, follow-up tickets, migration concerns. -->
