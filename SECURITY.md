# Security Policy

## Supported versions

Only the latest released minor version receives security fixes. v0.1.x is
the first supported line.

## Reporting a vulnerability

Do not open a public GitHub issue for security vulnerabilities. Report
privately via [GitHub private security
advisories](https://github.com/codercor/pruf/security/advisories/new) using
the "Report a vulnerability" button on the repository's Security tab. Include
a description, reproduction steps, and impact assessment if you can. If
GitHub advisories are unavailable to you, contact a maintainer directly via
their GitHub profile. Please do not disclose the issue publicly until a fix
is released.

We will acknowledge reports and keep reporters updated, but we do not commit
to fixed response-time SLAs.

## Scope

- The `pruf` code in this repository (`crates/pruf-core`, `crates/pruf-cli`)
  and its published binaries.
- Out of scope: vulnerabilities in provider APIs themselves, and issues in
  configurations you run `pruf` against (e.g. malicious YAML in your own
  configs) that do not execute code or leak secrets from `pruf`.

## Hardening already in place

- Secrets are never stored in configs or the cache; providers read keys from
  environment variables (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, or a custom
  `apiKeyEnvar`).
- `unsafe` code is forbidden across the workspace.
- TLS uses `rustls` only; no `openssl` or `native-tls`.
