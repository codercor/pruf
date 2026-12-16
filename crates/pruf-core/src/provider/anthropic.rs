use super::{Provider, ProviderFuture, ProviderRequest, ProviderResponse, send_json};
use crate::PrufError;
use crate::config::schema::ProviderConfig;
use serde_json::{Value, json};
use std::time::Instant;

const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
const DEFAULT_API_KEY_ENVAR: &str = "ANTHROPIC_API_KEY";
const ANTHROPIC_VERSION: &str = "2023-06-01";
const DEFAULT_MAX_TOKENS: u32 = 1024;

pub(super) struct Anthropic {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

fn messages_url(base: &str) -> String {
    let trimmed = base.trim_end_matches('/');
    if trimmed.ends_with("/v1") {
        format!("{trimmed}/messages")
    } else {
        format!("{trimmed}/v1/messages")
    }
}

fn api_key(envar: &Option<String>) -> Result<String, PrufError> {
    let name = envar.as_deref().unwrap_or(DEFAULT_API_KEY_ENVAR);
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(PrufError::Provider {
            message: format!("environment variable {name} is not set or is empty"),
            status: None,
            transient: false,
        }),
    }
}

const SONNET_PRICING: (f64, f64) = (3.0, 15.0);
const HAIKU_PRICING: (f64, f64) = (1.0, 5.0);
const PRICED_SONNET_MODELS: [&str; 5] = [
    "claude-sonnet-4",
    "claude-sonnet-4-20250514",
    "claude-sonnet-4-5",
    "claude-sonnet-4-5-20250929",
    "claude-sonnet-4-6",
];
const PRICED_HAIKU_MODELS: [&str; 2] = ["claude-haiku-4-5", "claude-haiku-4-5-20251001"];

fn pricing(model: &str) -> Option<(f64, f64)> {
    if PRICED_SONNET_MODELS.contains(&model) {
        Some(SONNET_PRICING)
    } else if PRICED_HAIKU_MODELS.contains(&model) {
        Some(HAIKU_PRICING)
    } else {
        None
    }
}

fn optional_usage_tokens(body: &Value, key: &str) -> Option<u64> {
    body.get("usage")
        .and_then(|usage| usage.get(key))
        .and_then(Value::as_u64)
}

fn extract_output(body: &Value) -> Result<String, PrufError> {
    let blocks = body
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| PrufError::Provider {
            message: "anthropic response is missing a content array".to_string(),
            status: None,
            transient: false,
        })?;
    let mut output = String::new();
    let mut saw_text = false;
    for block in blocks {
        if block.get("type").and_then(Value::as_str) == Some("text") {
            if let Some(text) = block.get("text").and_then(Value::as_str) {
                saw_text = true;
                output.push_str(text);
            }
        }
    }
    if !saw_text {
        return Err(PrufError::Provider {
            message: "anthropic response contains no text blocks".to_string(),
            status: None,
            transient: false,
        });
    }
    Ok(output)
}

fn usage_tokens(body: &Value, key: &str) -> u64 {
    optional_usage_tokens(body, key).unwrap_or(0)
}

impl Provider for Anthropic {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            let key = api_key(&self.config.api_key_envar)?;
            let url = messages_url(
                self.config
                    .api_base_url
                    .as_deref()
                    .unwrap_or(DEFAULT_BASE_URL),
            );

            let mut system_parts = Vec::new();
            let mut messages = Vec::new();
            for message in request.messages() {
                if message.get("role").and_then(Value::as_str) == Some("system") {
                    if let Some(content) = message.get("content").and_then(Value::as_str) {
                        system_parts.push(content.to_string());
                    }
                } else {
                    messages.push(message);
                }
            }

            let mut body = serde_json::Map::new();
            body.insert("model".to_string(), json!(self.model));
            body.insert("messages".to_string(), Value::Array(messages));
            body.insert(
                "max_tokens".to_string(),
                json!(self.config.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS)),
            );
            if !system_parts.is_empty() {
                body.insert("system".to_string(), json!(system_parts.join("\n")));
            }
            if let Some(temperature) = self.config.temperature {
                body.insert("temperature".to_string(), json!(temperature));
            }
            let body = Value::Object(body);

            let started = Instant::now();
            let body = send_json(
                self.client
                    .post(&url)
                    .header("x-api-key", key)
                    .header("anthropic-version", ANTHROPIC_VERSION)
                    .json(&body),
            )
            .await?;
            let latency_ms = started.elapsed().as_millis() as u64;

            let output = extract_output(&body)?;
            let prompt_tokens = usage_tokens(&body, "input_tokens");
            let completion_tokens = usage_tokens(&body, "output_tokens");
            let total_tokens = prompt_tokens.saturating_add(completion_tokens);
            let cost_usd = match (
                pricing(&self.model),
                optional_usage_tokens(&body, "input_tokens"),
                optional_usage_tokens(&body, "output_tokens"),
            ) {
                (Some((input_per_million, output_per_million)), Some(input), Some(output)) => Some(
                    (input as f64 / 1_000_000.0) * input_per_million
                        + (output as f64 / 1_000_000.0) * output_per_million,
                ),
                _ => None,
            };

            Ok(ProviderResponse {
                output,
                prompt_tokens,
                completion_tokens,
                total_tokens,
                latency_ms,
                cost_usd,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PrufError;
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_json, header, method, path},
    };

    fn provider(base: String) -> Anthropic {
        Anthropic {
            client: reqwest::Client::builder().build().unwrap(),
            model: "claude-sonnet-4-6".into(),
            config: ProviderConfig {
                api_base_url: Some(base),
                api_key_envar: Some("CARGO_PKG_NAME".into()),
                max_tokens: Some(40),
                temperature: Some(0.2),
                ..Default::default()
            },
        }
    }

    #[tokio::test]
    async fn system_and_text_blocks_usage_and_cost() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).and(path("/v1/messages"))
        .and(header("x-api-key",std::env::var("CARGO_PKG_NAME").unwrap()))
        .and(header("anthropic-version","2023-06-01"))
        .and(body_json(json!({"model":"claude-sonnet-4-6","system":"brief","max_tokens":40,"temperature":0.2,"messages":[{"role":"user","content":"q"}]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "content":[{"type":"text","text":"one "},{"type":"thinking","thinking":"skip"},{"type":"text","text":"two"}],
            "usage":{"input_tokens":100,"output_tokens":5}
        }))).expect(1).mount(&server).await;
        let p = provider(format!("{}/v1", server.uri()));
        let req = ProviderRequest {
            prompt: json!([{"role":"system","content":"brief"},{"role":"user","content":"q"}])
                .to_string(),
        };
        let r = p.call(&req).await.unwrap();
        assert_eq!(r.output, "one two");
        assert_eq!(
            (r.prompt_tokens, r.completion_tokens, r.total_tokens),
            (100, 5, 105)
        );
        assert!((r.cost_usd.unwrap() - 0.000375).abs() < 1e-12);
    }

    #[tokio::test]
    async fn incomplete_usage_and_unknown_deployments_do_not_imply_a_price() {
        for (model, usage) in [
            ("claude-sonnet-4-6", json!({"input_tokens": 20})),
            (
                "custom-claude-sonnet-4",
                json!({"input_tokens": 20, "output_tokens": 8}),
            ),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "content":[{"type":"text","text":"ok"}], "usage":usage
                })))
                .expect(1)
                .mount(&server)
                .await;
            let mut p = provider(server.uri());
            p.model = model.into();
            let response = p
                .call(&ProviderRequest { prompt: "q".into() })
                .await
                .unwrap();
            assert_eq!(response.prompt_tokens, 20);
            assert_eq!(response.cost_usd, None);
        }
    }

    #[tokio::test]
    async fn plain_prompt_http_failure_and_empty_blocks() {
        let server = MockServer::start().await;
        let p = provider(server.uri());
        let req = ProviderRequest { prompt: "q".into() };
        Mock::given(method("POST")).and(path("/v1/messages"))
        .and(body_json(json!({"model":"claude-sonnet-4-6","max_tokens":40,"temperature":0.2,"messages":[{"role":"user","content":"q"}]})))
        .respond_with(ResponseTemplate::new(429)).up_to_n_times(1).expect(1).mount(&server).await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"content":[]})))
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            p.call(&req).await,
            Err(PrufError::Provider {
                status: Some(429),
                ..
            })
        ));
        assert!(matches!(
            p.call(&req).await,
            Err(PrufError::Provider {
                status: None,
                transient: false,
                ..
            })
        ));
    }
}
