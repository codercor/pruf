pub mod middleware;

use crate::PrufError;
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone)]
pub struct ProviderRequest {
    pub prompt: String,
}

impl ProviderRequest {
    pub fn messages(&self) -> Vec<serde_json::Value> {
        todo!()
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

pub async fn send_json(request: reqwest::RequestBuilder) -> Result<serde_json::Value, PrufError> {
    todo!()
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
