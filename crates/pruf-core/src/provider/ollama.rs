use super::{Provider, ProviderFuture, ProviderRequest};
use crate::config::schema::ProviderConfig;

pub(super) struct Ollama {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

impl Provider for Ollama {
    fn call<'a>(&'a self, request: &'a ProviderRequest) -> ProviderFuture<'a> {
        todo!()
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
