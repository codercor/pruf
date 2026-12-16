use super::{Provider, ProviderFuture, ProviderRequest, ProviderResponse, send_json};
use crate::PrufError;
use crate::config::schema::ProviderConfig;
use serde_json::{Map, Value};
use std::time::Instant;

const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";
const DEFAULT_API_KEY_ENVAR: &str = "OPENAI_API_KEY";

pub(super) struct OpenAi {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

fn endpoint(base_url: Option<&str>) -> String {
    let base = base_url.unwrap_or(DEFAULT_BASE_URL).trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

fn api_key(envar: Option<&str>) -> Result<String, PrufError> {
    let name = envar.unwrap_or(DEFAULT_API_KEY_ENVAR);
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Ok(value),
        _ => Err(PrufError::Provider {
            message: format!("missing or empty API key environment variable \"{name}\""),
            status: None,
            transient: false,
        }),
    }
}

fn payload(model: &str, request: &ProviderRequest, config: &ProviderConfig) -> Value {
    let mut payload = Map::new();
    payload.insert("model".into(), Value::String(model.to_string()));
    payload.insert("messages".into(), Value::Array(request.messages()));
    if let Some(temperature) = config.temperature {
        payload.insert("temperature".into(), Value::from(temperature));
    }
    if let Some(max_tokens) = config.max_tokens {
        payload.insert("max_tokens".into(), Value::from(max_tokens));
    }
    if let Some(response_format) = &config.response_format {
        payload.insert("response_format".into(), response_format.clone());
    }
    Value::Object(payload)
}

fn estimate_cost(
    model: &str,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
) -> Option<f64> {
    let (input_per_million, output_per_million) = match model {
        "gpt-4o" | "gpt-4o-2024-08-06" | "gpt-4o-2024-11-20" => (2.50, 10.00),
        "gpt-4o-mini" | "gpt-4o-mini-2024-07-18" => (0.15, 0.60),
        _ => return None,
    };
    let prompt_tokens = prompt_tokens?;
    let completion_tokens = completion_tokens?;
    Some(
        prompt_tokens as f64 / 1_000_000.0 * input_per_million
            + completion_tokens as f64 / 1_000_000.0 * output_per_million,
    )
}

impl Provider for OpenAi {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            let key = api_key(self.config.api_key_envar.as_deref())?;
            let body = payload(&self.model, request, &self.config);
            let started = Instant::now();
            let response = send_json(
                self.client
                    .post(endpoint(self.config.api_base_url.as_deref()))
                    .bearer_auth(key)
                    .json(&body),
            )
            .await?;
            let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let output = response
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .ok_or_else(|| PrufError::Provider {
                    message: "provider response missing message content".to_string(),
                    status: None,
                    transient: false,
                })?
                .to_string();
            let usage = response.get("usage").and_then(Value::as_object);
            let token = |key: &str| {
                usage
                    .and_then(|usage| usage.get(key))
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            };
            let prompt_tokens = token("prompt_tokens");
            let completion_tokens = token("completion_tokens");
            let total_tokens = usage
                .and_then(|usage| usage.get("total_tokens"))
                .and_then(Value::as_u64)
                .unwrap_or_else(|| prompt_tokens.saturating_add(completion_tokens));
            let cost_usd = estimate_cost(
                &self.model,
                usage
                    .and_then(|usage| usage.get("prompt_tokens"))
                    .and_then(Value::as_u64),
                usage
                    .and_then(|usage| usage.get("completion_tokens"))
                    .and_then(Value::as_u64),
            );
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

    fn provider(base: String) -> OpenAi {
        OpenAi {
            client: reqwest::Client::builder().build().unwrap(),
            model: "gpt-4o-mini".into(),
            config: ProviderConfig {
                api_base_url: Some(base),
                api_key_envar: Some("CARGO_PKG_NAME".into()),
                ..Default::default()
            },
        }
    }

    #[tokio::test]
    async fn custom_endpoint_auth_chat_usage_and_cost() {
        let server = MockServer::start().await;
        let messages = json!([{"role":"system","content":"short"},{"role":"user","content":"q"}]);
        Mock::given(method("POST")).and(path("/proxy/v1/chat/completions"))
        .and(header("authorization",format!("Bearer {}",std::env::var("CARGO_PKG_NAME").unwrap())))
        .and(body_json(json!({"messages":messages,"model":"gpt-4o-mini","max_tokens":10,"temperature":0.3,"response_format":{"type":"json_object"}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices":[{"message":{"content":"ok"}}],"usage":{"prompt_tokens":100,"completion_tokens":10,"total_tokens":110}
        }))).expect(1).mount(&server).await;
        let mut p = provider(format!("{}/proxy/v1/", server.uri()));
        p.config.max_tokens = Some(10);
        p.config.temperature = Some(0.3);
        p.config.response_format = Some(json!({"type":"json_object"}));
        let r = p
            .call(&ProviderRequest {
                prompt: messages.to_string(),
            })
            .await
            .unwrap();
        assert_eq!(r.output, "ok");
        assert_eq!(
            (r.prompt_tokens, r.completion_tokens, r.total_tokens),
            (100, 10, 110)
        );
        assert!((r.cost_usd.unwrap() - 0.000021).abs() < 1e-12);
    }

    #[tokio::test]
    async fn incomplete_usage_and_unknown_deployments_do_not_imply_a_price() {
        for (model, usage) in [
            ("gpt-4o-mini", json!({"total_tokens": 20})),
            (
                "gpt-4o-custom",
                json!({"prompt_tokens": 12, "completion_tokens": 8}),
            ),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "choices":[{"message":{"content":"ok"}}], "usage":usage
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
            assert_eq!(response.total_tokens, 20);
            assert_eq!(response.cost_usd, None);
        }
    }

    #[tokio::test]
    async fn missing_env_then_http_error_and_missing_content() {
        let server = MockServer::start().await;
        let mut p = provider(server.uri());
        let req = ProviderRequest { prompt: "q".into() };
        p.config.api_key_envar = Some("PRUF_ABSENT_OPENAI_TEST_ENV_73482".into());
        assert!(
            p.call(&req)
                .await
                .unwrap_err()
                .to_string()
                .contains("PRUF_ABSENT_OPENAI_TEST_ENV_73482")
        );
        assert!(server.received_requests().await.unwrap().is_empty());
        p.config.api_key_envar = Some("CARGO_PKG_NAME".into());
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .and(body_json(
                json!({"model":"gpt-4o-mini","messages":[{"role":"user","content":"q"}]}),
            ))
            .respond_with(ResponseTemplate::new(401))
            .up_to_n_times(1)
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"choices":[]})))
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            p.call(&req).await,
            Err(PrufError::Provider {
                status: Some(401),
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
