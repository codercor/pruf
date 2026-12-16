mod anthropic;
pub mod middleware;
mod ollama;
mod openai;

use crate::PrufError;
use crate::cache::CacheKey;
use crate::config::ResolvedProvider;
use middleware::ResilientProvider;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub prompt: String,
}

impl ProviderRequest {
    pub fn messages(&self) -> Vec<serde_json::Value> {
        let parsed: Option<serde_json::Value> = serde_json::from_str(&self.prompt).ok();
        if let Some(serde_json::Value::Array(items)) = parsed {
            if !items.is_empty()
                && items.iter().all(|item| {
                    item.get("role")
                        .and_then(serde_json::Value::as_str)
                        .is_some()
                        && item
                            .get("content")
                            .and_then(serde_json::Value::as_str)
                            .is_some()
                })
            {
                return items;
            }
        }
        vec![serde_json::json!({"role": "user", "content": self.prompt})]
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProviderResponse {
    pub output: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    pub latency_ms: u64,
    pub cost_usd: Option<f64>,
}

pub type ProviderFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ProviderResponse, PrufError>> + Send + 'a>>;

pub trait Provider: Send + Sync {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a>;
}

pub struct ProviderRegistry;

#[derive(Default)]
pub struct ProviderPool {
    providers: std::sync::Mutex<std::collections::HashMap<String, Arc<dyn Provider>>>,
}

impl ProviderPool {
    pub async fn call(
        &self,
        spec: &ResolvedProvider,
        request: &ProviderRequest,
        cache: &crate::cache::CacheStore,
    ) -> Result<(ProviderResponse, bool), PrufError> {
        let params = config_params(&spec.id, &spec.config);
        let key = CacheKey::new(&spec.id, model_of(&spec.id), &request.prompt, &params)?;
        if let Some(payload) = cache.get(&key)? {
            let response = serde_json::from_slice::<ProviderResponse>(&payload).map_err(|err| {
                PrufError::Cache(format!(
                    "corrupt cached payload for provider `{}`: {err}",
                    spec.id
                ))
            })?;
            return Ok((response, true));
        }
        let provider = self.provider_for(spec, &params)?;
        let response = provider.call(request).await?;
        let payload =
            serde_json::to_vec(&response).map_err(|err| PrufError::Cache(err.to_string()))?;
        cache.put(&key, payload).await?;
        Ok((response, false))
    }

    fn provider_for(
        &self,
        spec: &ResolvedProvider,
        params: &serde_json::Value,
    ) -> Result<Arc<dyn Provider>, PrufError> {
        // Quotas affect the shared limiter, but never the response cache key.
        let pool_key = format!("{}\0{}\0{:?}", spec.id, params, spec.config.rate_limit_rps);
        let mut guard = self.providers.lock().map_err(|_| PrufError::Provider {
            message: "provider pool lock poisoned".to_string(),
            status: None,
            transient: false,
        })?;
        if let Some(existing) = guard.get(&pool_key) {
            return Ok(existing.clone());
        }
        let provider = ProviderRegistry::build(spec)?;
        guard.insert(pool_key, provider.clone());
        Ok(provider)
    }
}

fn model_of(id: &str) -> &str {
    if let Some(model) = id.strip_prefix("openai:chat:") {
        return model;
    }
    if let Some(model) = id.strip_prefix("anthropic:messages:") {
        return model;
    }
    if let Some(rest) = id.strip_prefix("ollama:") {
        return rest.strip_prefix("chat:").unwrap_or(rest);
    }
    ""
}

fn config_params(id: &str, config: &crate::config::schema::ProviderConfig) -> serde_json::Value {
    let mut api_base_url = config.api_base_url.clone();
    if api_base_url.is_none() && id.starts_with("ollama:") {
        api_base_url = std::env::var("OLLAMA_BASE_URL")
            .ok()
            .filter(|value| !value.trim().is_empty());
    }
    let mut params = serde_json::json!({
        "apiBaseUrl": api_base_url,
        "apiKeyEnvar": config.api_key_envar,
        "temperature": config.temperature,
        "maxTokens": config.max_tokens,
        "responseFormat": config.response_format,
    });
    params.sort_all_objects();
    params
}

impl ProviderRegistry {
    pub fn build(spec: &ResolvedProvider) -> Result<Arc<dyn Provider>, PrufError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| PrufError::Provider {
                message: "failed to build HTTP client".to_string(),
                status: None,
                transient: false,
            })?;
        let id = spec.id.as_str();
        let invalid = || PrufError::Config(format!("unsupported or empty provider id: {id}"));
        let inner: Arc<dyn Provider> = if let Some(model) = id.strip_prefix("openai:chat:") {
            if model.is_empty() {
                return Err(invalid());
            }
            Arc::new(openai::OpenAi {
                client,
                model: model.to_string(),
                config: spec.config.clone(),
            })
        } else if let Some(model) = id.strip_prefix("anthropic:messages:") {
            if model.is_empty() {
                return Err(invalid());
            }
            Arc::new(anthropic::Anthropic {
                client,
                model: model.to_string(),
                config: spec.config.clone(),
            })
        } else if let Some(rest) = id.strip_prefix("ollama:") {
            let model = rest.strip_prefix("chat:").unwrap_or(rest);
            if model.is_empty() {
                return Err(invalid());
            }
            Arc::new(ollama::Ollama {
                client,
                model: model.to_string(),
                config: spec.config.clone(),
            })
        } else {
            return Err(invalid());
        };
        Ok(Arc::new(ResilientProvider::new(
            inner,
            spec.config.rate_limit_rps,
            3,
        )))
    }
}

pub async fn send_json(request: reqwest::RequestBuilder) -> Result<serde_json::Value, PrufError> {
    let response = match request.send().await {
        Ok(response) => response,
        Err(err) => {
            let transient = err.is_timeout() || err.is_connect();
            let message = if err.is_timeout() {
                "provider request timed out".to_string()
            } else if err.is_connect() {
                "provider connection failed".to_string()
            } else {
                "provider request failed".to_string()
            };
            return Err(PrufError::Provider {
                message,
                status: None,
                transient,
            });
        }
    };
    let status = response.status();
    if !status.is_success() {
        return Err(PrufError::Provider {
            message: format!("provider returned HTTP {}", status.as_u16()),
            status: Some(status.as_u16()),
            transient: false,
        });
    }
    let body = response
        .json::<serde_json::Value>()
        .await
        .map_err(|_| PrufError::Provider {
            message: "provider returned an invalid JSON body".to_string(),
            status: None,
            transient: false,
        })?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    #[test]
    fn messages_preserve_roles_and_wrap_plain_prompts() {
        let chat =
            json!([{"role":"system","content":"be brief"},{"role":"user","content":"hello"}]);
        let req = ProviderRequest {
            prompt: chat.to_string(),
        };
        assert_eq!(req.messages(), chat.as_array().unwrap().clone());
        for text in ["say hello", "[1,2]", "[]", "[{}]"] {
            let req = ProviderRequest {
                prompt: text.into(),
            };
            assert_eq!(req.messages(), vec![json!({"role":"user","content":text})]);
        }
    }

    #[tokio::test]
    async fn pool_only_throttles_providers_with_a_configured_rate() {
        use crate::cache::CacheStore;
        use crate::config::{resolve, schema::PromptfooConfig};
        use std::time::Instant;

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({"message":{"content":"ok"}})),
            )
            .expect(52)
            .mount(&server)
            .await;
        let yaml = format!(
            "prompts: [hi]
providers:
  - id: ollama:test
    config: {{apiBaseUrl: '{0}'}}
  - id: ollama:test
    config: {{apiBaseUrl: '{0}', rateLimitRps: 1}}",
            server.uri()
        );
        let plan = resolve(PromptfooConfig::parse(&yaml).unwrap()).unwrap();
        let pool = ProviderPool::default();
        let cache = CacheStore::disabled();
        let request = ProviderRequest {
            prompt: "hi".into(),
        };
        let start = Instant::now();
        for _ in 0..50 {
            pool.call(&plan.providers[0], &request, &cache)
                .await
                .unwrap();
        }
        assert!(start.elapsed() < Duration::from_secs(3));
        assert!(plan.warnings.is_empty());

        let start = Instant::now();
        for _ in 0..2 {
            pool.call(&plan.providers[1], &request, &cache)
                .await
                .unwrap();
        }
        assert!(start.elapsed() >= Duration::from_millis(900));
    }

    #[tokio::test]
    async fn registry_routes_hosted_providers_to_configured_servers() {
        use crate::config::schema::ProviderConfig;
        use wiremock::matchers::path;
        let server = MockServer::start().await;
        for (id, route, body, expected) in [
            (
                "openai:chat:custom",
                "/v1/chat/completions",
                json!({"choices":[{"message":{"content":"A"}}]}),
                "A",
            ),
            (
                "anthropic:messages:custom",
                "/v1/messages",
                json!({"content":[{"type":"text","text":"B"}]}),
                "B",
            ),
        ] {
            Mock::given(method("POST"))
                .and(path(route))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .expect(1)
                .mount(&server)
                .await;
            let spec = ResolvedProvider {
                id: id.into(),
                label: None,
                config: ProviderConfig {
                    api_key_envar: Some("CARGO_PKG_NAME".into()),
                    api_base_url: Some(server.uri()),
                    ..Default::default()
                },
            };
            let provider = ProviderRegistry::build(&spec).unwrap();
            let response = provider
                .call(&ProviderRequest {
                    prompt: "hi".into(),
                })
                .await
                .unwrap();
            assert_eq!(response.output, expected);
            assert_eq!(response.cost_usd, None);
        }
    }

    #[tokio::test]
    async fn transport_preserves_status_without_response_body_or_url_and_rejects_bad_json() {
        let client = reqwest::Client::builder().build().unwrap();
        for status in [200, 401, 429, 503] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .respond_with(ResponseTemplate::new(status).set_body_string("private-body"))
                .expect(1)
                .mount(&server)
                .await;
            let err = send_json(client.post(format!("{}/private-path", server.uri())))
                .await
                .unwrap_err();
            assert!(!err.to_string().contains("private-body"));
            assert!(!err.to_string().contains("private-path"));
            let PrufError::Provider {
                status: code,
                transient,
                ..
            } = err
            else {
                panic!()
            };
            assert_eq!(code, (status != 200).then_some(status));
            assert!(!transient);
        }
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok":true})))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            send_json(client.post(server.uri())).await.unwrap()["ok"],
            true
        );
    }
}
