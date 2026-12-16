mod anthropic;
pub mod middleware;
mod ollama;
mod openai;

use crate::PrufError;
use crate::config::ResolvedProvider;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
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

impl ProviderRegistry {
    pub fn build(spec: &ResolvedProvider) -> Result<Arc<dyn Provider>, PrufError> {
        todo!()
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
