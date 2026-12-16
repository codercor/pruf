use super::{Provider, ProviderFuture, ProviderRequest};
use crate::config::schema::ProviderConfig;

pub(super) struct Anthropic {
    pub(super) client: reqwest::Client,
    pub(super) model: String,
    pub(super) config: ProviderConfig,
}

impl Provider for Anthropic {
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
