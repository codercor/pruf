# pruf v0.1.0 Launch Kit

Use these drafts once the release is public. [Publication steps](#publishing-v010) are at the end. The [benchmark table and reproduction commands](../README.md#benchmark) cover the macOS arm64 release build and Promptfoo 0.128.0 on the same M4 Pro.

## Show HN

**Show HN: Pruf – Run Promptfoo YAML evaluations with a single Rust binary**

https://github.com/codercor/pruf

### First comment

I built pruf for a fairly small job. Given a set of prompts and test cases, run them against one or more models, fail CI if the assertions fail, and leave a report I can open without starting a server.

It reads a subset of promptfooconfig.yaml. OpenAI Chat, Anthropic Messages and Ollama work today. You can use string checks, JSON Schema or an LLM judge. If your suite calls JS or Python, pruf can't run those parts.

From a checkout with pruf and Ollama installed, try this.

    ollama pull qwen3-vl:2b
    cd examples/quickstart
    pruf eval -o report.html

One tradeoff showed up in the benchmarks. On my M4 Pro, --version took 4.6 ms for pruf and 708.5 ms for Promptfoo 0.128.0. Peak RSS for 100 mock cases was 13.4 vs 263.4 MiB. Promptfoo ran those cases faster, 1.072 s vs 9.210 s. Even at 16 concurrent jobs, pruf limits each provider to 10 requests per second after an initial burst. The benchmark script is in the repo.

If you already use Promptfoo in CI, which assertion or config field would you miss first?

## r/rust

**pruf 0.1.0 — A Rust CLI for LLM evaluations with bounded concurrency and an embedded cache**

[Source and benchmarks](https://github.com/codercor/pruf) · MIT

I released a Rust runner for a subset of `promptfooconfig.yaml`. The macOS arm64 release build is 19.8 MiB. A single invocation can write JSON, JUnit and standalone HTML.

Two limits interact in the runner. A Tokio semaphore bounds in-flight jobs across the provider × prompt × test matrix. Each provider also has a governor quota of 10 requests per second. Transient failures retry with exponential backoff and take another permit from the rate limiter.

That distinction shows up with a fast loopback mock. At `-j 16 --no-cache`, 100 cases averaged 9.210 s for pruf and 1.072 s for Promptfoo 0.128.0 over five runs on an M4 Pro. Peak RSS in a separate run was 13.4 vs 263.4 MiB. I'd be interested in how others set quotas when local and hosted models share a queue.

For repeat runs, a BLAKE3 key over the rendered request and provider settings indexes a redb cache. The HTTP tests use wiremock, so you can run the suite without provider keys. The core library has no terminal dependencies, and all HTTP providers use reqwest with rustls.

## r/LocalLLaMA

**Test an Ollama prompt against a CSV and inspect failures offline**

I ran three yes/no questions against `qwen3-vl:2b` with pruf, a Rust CLI that reads a subset of Promptfoo YAML. All three passed on my M4 Pro. One thing I learned testing this model was that a five-token output cap could give me an empty answer even on a yes/no prompt. The example leaves that cap unset.

With Rust installed and Ollama running, try it locally.

    git clone https://github.com/codercor/pruf
    cd pruf
    cargo install --locked --path crates/pruf-cli
    cd examples/quickstart
    ollama pull qwen3-vl:2b
    pruf eval -o report.html

Open `report.html` in a browser and expand a row to see the rendered prompt, output and checks. The whole report works offline.

Try changing the expected answer for “Is fire cold?” in `tests.csv` to `yes`. Rerun the same command. If the model answered `no`, the assertion now fails and the CLI exits 1. Editing just the expected answer lets you recheck the cached response without generating it again. Use `--no-cache` for a fresh run.

[Example files](https://github.com/codercor/pruf/tree/main/examples/quickstart)

## X thread

**1/4**

I released pruf, a Rust CLI for a subset of Promptfoo YAML. Run one command to test prompts against Ollama, OpenAI or Anthropic, gate CI and get an HTML report you can open offline. No Node.js required.

https://github.com/codercor/pruf

**2/4**

On an M4 Pro, fresh processes running --version averaged 4.6 ms for pruf and 708.5 ms for Promptfoo 0.128.0. Peak RSS during a 100-case loopback eval was 13.4 vs 263.4 MiB. The macOS arm64 release binary is 19.8 MiB.

**3/4**

Promptfoo finished the mock eval faster. With 16 jobs and caching off, it averaged 1.072 s across five runs vs 9.210 s for pruf. After an initial burst, pruf limits each provider to 10 requests/s. The mock skips model inference.

**4/4**

Try the three-question Ollama example. Change an expected answer in tests.csv and rerun against cached responses. You can inspect the failing assertion without spending another token.

https://github.com/codercor/pruf/tree/main/examples/quickstart

## GitHub repository metadata

**Description**

Rust engine for promptfooconfig.yaml evals. Parallel matrix, per-provider rate limiting, embedded cache, OpenAI, Anthropic and Ollama providers, CI exit codes.

**Tagline**

Runs promptfooconfig.yaml evals in a single Rust binary.

**Topics**

llm evaluation rust cli testing ollama openai anthropic promptfoo

## Publishing v0.1.0

Run these commands from a clean `main` checkout as the maintainer. They assume the two repositories are new, `gh` is signed in as codercor and there is no existing origin. Skip creation for repositories that already exist.

```sh
gh repo create codercor/pruf --public --source=. --remote=origin
gh repo create codercor/homebrew-tap --public --add-readme
gh secret set HOMEBREW_TAP_TOKEN --repo codercor/pruf
git push -u origin main
```

Enter a token with contents write access to the tap repository at the secret prompt. Enable private vulnerability reporting in the pruf repository settings. Wait for the CI workflow on this commit to pass before tagging.

```sh
git tag -a v0.1.0 -m "pruf v0.1.0"
git push origin refs/tags/v0.1.0
```

The release workflow creates the GitHub release and pushes `Formula/pruf.rb` to the tap. The Python workflow builds five wheels and one source archive as workflow artifacts. Wait for both workflows to succeed and check the release before publishing the registry packages.

### Verify the archives and publish npm packages

Use an authenticated npm account with publishing rights. The packaging script needs Node.js, tar with xz support and unzip. Publish all five platform packages before the launcher.

```sh
assets=$(mktemp -d)
gh release download v0.1.0 --dir "$assets"
(cd "$assets" && shasum -a 256 --check SHA256SUMS)
node npm/pruf/pack-platforms.mjs "$assets"
for package in "$assets"/npm/pruf-eval-*; do
  npm publish "$package" --access public || break
done
```

Confirm that all five packages published successfully, then run `npm publish ./npm/pruf --access public`.

### Publish Python packages

Use the successful run for this tag. Inspect all six distributions before uploading them with PyPI credentials.

```sh
run=$(gh run list --workflow python.yml --commit "$(git rev-list -n 1 v0.1.0)" --event push --status success --limit 1 --json databaseId --jq '.[0].databaseId')
wheels=$(mktemp -d)
gh run download "$run" --dir "$wheels"
uvx twine check --strict "$wheels"/*/*
uvx twine upload "$wheels"/*/*
```

Verify `brew install codercor/tap/pruf`, `uvx --from pruf-eval pruf --version` and `npx --yes --package=pruf-eval -- pruf --version`. Exercise the [example Action](../examples/ci-github-actions/eval.yml) on a trusted project and check both artifacts before announcing.
