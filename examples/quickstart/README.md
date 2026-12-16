# pruf Quickstart: local Ollama, zero API keys

This example runs a 3-case evaluation against a local [Ollama](https://ollama.com) model (`qwen3-vl:2b`). No API keys, no cloud accounts, no Node.js.

## Layout

```
examples/quickstart/
├── README.md
├── promptfooconfig.yaml   # eval config: providers, prompts, tests, defaultTest
├── prompts/assistant.txt  # prompt template, {{question}} filled from CSV
└── tests.csv              # test cases: __description, question, __expected
```

## Prerequisites

1. Install [Ollama](https://ollama.com/download) and make sure it is running (default `http://localhost:11434`).
2. Pull the model:

   ```sh
   ollama pull qwen3-vl:2b
   ```

If Ollama lives elsewhere, point pruf at it without touching the config:

```sh
export OLLAMA_BASE_URL=http://my-ollama-host:11434
```

## Run

From this directory:

```sh
pruf eval -c promptfooconfig.yaml -o report.html
```

- The terminal prints a pass/fail table. The exit code is non-zero when any assertion fails, so the same command works as a CI gate.
- `-o` is repeatable and accepts `.json`, `.xml` (JUnit), and `.html` reports, e.g. `-o results.json -o junit.xml -o report.html`.
- Speed up larger matrices with `-j <concurrency>` (default 4).
- Repeat runs hit the local cache (`.pruf-cache.redb`). Use `--no-cache` to force fresh calls, or `pruf cache clear` to reset.

Run `pruf view` to print the report path, then open that file in your browser. It works offline.

```sh
pruf view report.html
```

## How the assertions work

- `tests.csv` uses the `__expected` column, which pruf turns into a strict `equals` assertion per case — the model must answer with the exact single word (`yes` / `no`).
- `defaultTest` adds a `contains-any: [yes, no]` assertion to every case. It checks for either word. The CSV equality check catches wrong answers and extra text.
- The provider pins `temperature: 0` to reduce variation. Exact wording may still vary by model version.

Swap in your own questions by editing `tests.csv`: any column other than `__description` / `__expected` becomes a template variable you can reference in `prompts/assistant.txt`.
