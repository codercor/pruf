use super::{Provider, ProviderFuture, ProviderRequest};
use crate::config::schema::ProviderConfig;

pub(super) struct OpenAi {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

impl Provider for OpenAi {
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
