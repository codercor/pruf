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

## Running evaluations safely

- Review configs before supplying provider credentials. A config can choose both
  an environment variable and a custom API endpoint. Only run trusted configs
  in jobs with secrets.
- Use environment variables such as `OPENAI_API_KEY` and `ANTHROPIC_API_KEY`
  for credentials. Keep sensitive data out of prompts, examples and logs.
- Treat reports, cache files and CI artifacts as sensitive. Reports can contain
  rendered prompts and model output. Run `pruf eval --no-cache` to bypass the
  response cache and restrict access to any exported reports.
