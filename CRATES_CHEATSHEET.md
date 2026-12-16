# CRATES_CHEATSHEET.md — Exact Pinned Crate API Reference

All snippets below match the **exact crate versions locked in `Cargo.toml` / `Cargo.lock`** (Rust edition `2024`, `rustc 1.100+`). Follow these APIs directly — do NOT guess older v0.x/v1.x/v2.x signatures.

---

## 1. `yaml_serde` (`0.10.7`)
> **FORBIDDEN:** `serde_yaml`, `serde_yml`.

```rust
use std::collections::BTreeMap;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct MiniConfig {
    description: Option<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, yaml_serde::Value>,
}

let cfg: MiniConfig = yaml_serde::from_str(yaml_text)?;
let serialized: String = yaml_serde::to_string(&cfg)?;
```

---

## 2. `redb` (`5.0.1`)
> **FORBIDDEN:** `rusqlite`, `sqlx`, SQLite.
> Note: In `redb 5.x`, always import `ReadableDatabase` and `ReadableTable`, and use `get_owned` (or `get`) to read values cleanly.

```rust
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};

const CACHE_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("eval_cache");

let db = Database::create(db_path)?;

// Write transaction (wrap in tokio::task::spawn_blocking from async code)
{
    let write_txn = db.begin_write()?;
    {
        let mut table = write_txn.open_table(CACHE_TABLE)?;
        table.insert("key_hex", b"payload_bytes".as_slice())?;
    }
    write_txn.commit()?;
}

// Read transaction
let read_txn = db.begin_read()?;
let table = read_txn.open_table(CACHE_TABLE)?;
let hit: Option<Vec<u8>> = table.get("key_hex")?.map(|guard| guard.value().to_vec());
```

---

## 3. `blake3` (`1.8.9`)

```rust
let mut hasher = blake3::Hasher::new();
hasher.update(b"openai:chat:gpt-4o-mini");
hasher.update(b"\0");
hasher.update(rendered_prompt.as_bytes());
let key_hex: String = hasher.finalize().to_hex().to_string();
```

---

## 4. `minijinja` (`3.1.0`, features: `["serde", "json"]`)
> Includes Nunjucks-compatible custom `dump` filter (`{{ val | dump }}` and `{{ val | dump(2) }}`).

```rust
use minijinja::{Environment, Error, ErrorKind, Value, value::Serde};

fn dump_filter(value: Value, indent: Option<usize>) -> Result<String, Error> {
    let rendered = match indent {
        Some(spaces) if spaces > 0 => serde_json::to_string_pretty(&value),
        _ => serde_json::to_string(&value),
    };
    rendered.map_err(|err| Error::new(ErrorKind::InvalidOperation, err.to_string()))
}

let mut env = Environment::new();
env.add_filter("dump", dump_filter);
let output = env.render_str(
    "Hello {{ user.name }}: {{ items | dump }}",
    Value::from(Serde(&vars_json)),
)?;
```

---

## 5. `reqwest` (`0.13.5`, `default-features = false`, features: `["rustls", "json", "charset", "http2", "gzip"]`)
> **FORBIDDEN:** `openssl`, `native-tls`. Note: in `reqwest 0.13`, the TLS feature is `"rustls"` (NOT `"rustls-tls"`).

```rust
use std::time::Duration;
use reqwest::Client;

let client = Client::builder()
    .timeout(Duration::from_secs(60))
    .build()?;

let resp = client
    .post(format!("{base_url}/v1/chat/completions"))
    .bearer_auth(&api_key)
    .json(&payload)
    .send()
    .await?;

let status = resp.status();
let body: serde_json::Value = resp.json().await?;
```

---

## 6. `governor` (`0.10.4`)

```rust
use std::num::NonZeroU32;
use std::sync::Arc;
use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};

let rps = NonZeroU32::new(10).ok_or_else(|| /* PrufError */ ...)?;
let limiter: Arc<DefaultDirectRateLimiter> = Arc::new(RateLimiter::direct(Quota::per_second(rps)));

// Inside async provider call (after cache miss):
limiter.until_ready().await;
```

---

## 7. `backon` (`1.7.1`, features: `["tokio-sleep"]`)

```rust
use std::time::Duration;
use backon::{ExponentialBuilder, Retryable};

let backoff = ExponentialBuilder::default()
    .with_min_delay(Duration::from_millis(200))
    .with_max_delay(Duration::from_secs(10))
    .with_max_times(3)
    .with_jitter();

let response = (|| async { call_once().await })
    .retry(backoff)
    .sleep(tokio::time::sleep)
    .when(|err| err.is_retryable())
    .notify(|err, dur| {
        tracing::warn!(error = %err, delay_ms = dur.as_millis(), "retrying provider call");
    })
    .await?;
```

---

## 8. `jsonschema` (`0.66.1`)

```rust
use serde_json::Value;

let validator = jsonschema::validator_for(&schema_value)?;
let is_ok: bool = validator.is_valid(&instance_value);
if let Err(err) = validator.validate(&instance_value) {
    let reason = err.to_string();
}
```

---

## 9. `wiremock` (`0.6.5`, `dev-dependencies`)

```rust
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn mocks_openai_endpoint() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "choices": [{ "message": { "content": "hello" } }],
            "usage": { "prompt_tokens": 5, "completion_tokens": 1, "total_tokens": 6 }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let base_url = server.uri();
    // Pass base_url into provider config and assert response...
}
```
