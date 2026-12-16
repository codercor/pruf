use super::{Provider, ProviderFuture, ProviderRequest, ProviderResponse};
use crate::PrufError;
use crate::config::schema::ProviderConfig;
use serde_json::{Value, json};
use std::time::Instant;

pub(super) struct Ollama {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

fn base_url(config: &ProviderConfig) -> String {
    config
        .api_base_url
        .clone()
        .or_else(|| std::env::var("OLLAMA_BASE_URL").ok())
        .unwrap_or_else(|| "http://localhost:11434".to_string())
        .trim_end_matches('/')
        .to_string()
}

impl Provider for Ollama {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        Box::pin(async move {
            let mut options = serde_json::Map::new();
            if let Some(temperature) = self.config.temperature {
                options.insert("temperature".into(), json!(temperature));
            }
            if let Some(max_tokens) = self.config.max_tokens {
                options.insert("num_predict".into(), json!(max_tokens));
            }
            let payload = json!({
                "model": self.model,
                "messages": request.messages(),
                "stream": false,
                "options": Value::Object(options),
            });
            let started = Instant::now();
            let body = super::send_json(
                self.client
                    .post(format!("{}/api/chat", base_url(&self.config)))
                    .json(&payload),
            )
            .await?;
            let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let output = body
                .pointer("/message/content")
                .and_then(Value::as_str)
                .ok_or_else(|| PrufError::Provider {
                    message: "ollama response missing message content".to_string(),
                    status: None,
                    transient: false,
                })?;
            let prompt_tokens = body
                .get("prompt_eval_count")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let completion_tokens = body.get("eval_count").and_then(Value::as_u64).unwrap_or(0);
            Ok(ProviderResponse {
                output: output.to_string(),
                total_tokens: prompt_tokens.saturating_add(completion_tokens),
                prompt_tokens,
                completion_tokens,
                latency_ms,
                cost_usd: Some(0.0),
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
        matchers::{body_json, method, path},
    };

    use crate::config::ResolvedProvider;
    use crate::provider::ProviderRegistry;

    fn spec(id: &str, base: String) -> ResolvedProvider {
        ResolvedProvider {
            id: id.into(),
            label: None,
            config: ProviderConfig {
                api_base_url: Some(base),
                temperature: Some(0.5),
                max_tokens: Some(20),
                ..Default::default()
            },
        }
    }

    #[tokio::test]
    async fn registry_both_forms_preserve_model_tags_and_usage() {
        let server = MockServer::start().await;
        Mock::given(method("POST")).and(path("/api/chat"))
        .and(body_json(json!({"model":"llama3:8b","messages":[{"role":"user","content":"hi"}],"stream":false,"options":{"temperature":0.5,"num_predict":20}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"message":{"content":"hey"},"prompt_eval_count":4,"eval_count":2})))
        .expect(2).mount(&server).await;
        for id in ["ollama:llama3:8b", "ollama:chat:llama3:8b"] {
            let p = ProviderRegistry::build(&spec(id, format!("{}/", server.uri()))).unwrap();
            let r = p
                .call(&ProviderRequest {
                    prompt: "hi".into(),
                })
                .await
                .unwrap();
            assert_eq!(r.output, "hey");
            assert_eq!(
                (r.prompt_tokens, r.completion_tokens, r.total_tokens),
                (4, 2, 6)
            );
            assert_eq!(r.cost_usd, Some(0.0));
        }
    }

    #[tokio::test]
    async fn rejects_invalid_ids_and_maps_failure() {
        let server = MockServer::start().await;
        for id in [
            "unknown:chat:m",
            "ollama:",
            "ollama:chat:",
            "openai:chat:",
            "anthropic:messages:",
            "openai:other:m",
        ] {
            assert!(
                matches!(
                    ProviderRegistry::build(&spec(id, server.uri())),
                    Err(PrufError::Config(_))
                ),
                "{id}"
            );
        }
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(ResponseTemplate::new(404))
            .expect(1)
            .mount(&server)
            .await;
        let p = ProviderRegistry::build(&spec("ollama:x", server.uri())).unwrap();
        assert!(matches!(
            p.call(&ProviderRequest {
                prompt: "hi".into()
            })
            .await,
            Err(PrufError::Provider {
                status: Some(404),
                ..
            })
        ));
    }
}
