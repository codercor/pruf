use super::{Assertion, AssertionResult, CacheStore, ProviderPool, PrufError, Vars};

pub async fn evaluate(
    assertion: &Assertion,
    output: &str,
    vars: &Vars,
    pool: &ProviderPool,
    cache: &CacheStore,
) -> Result<AssertionResult, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    fn rubric(server: &MockServer) -> Assertion {
        serde_json::from_value(json!({
            "type":"llm-rubric","value":"mentions {{city}}","threshold":0.8,"weight":2,
            "provider":{"id":"ollama:judge","config":{"apiBaseUrl":server.uri()}}
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn threshold_boundary_and_cache_reuse() {
        let server = MockServer::start().await;
        let answer = json!({"pass":true,"score":0.8,"reason":"correct"});
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"message":{"content":answer.to_string()}})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let path = std::env::temp_dir().join(format!("pruf-rubric-{}.redb", std::process::id()));
        let cache = CacheStore::open(&path).unwrap();
        cache.clear().await.unwrap();
        let mut a = rubric(&server);
        let vars = Vars::from([("city".into(), json!("Paris"))]);
        let pool = ProviderPool::default();
        let r = evaluate(&a, "candidate text", &vars, &pool, &cache)
            .await
            .unwrap();
        assert!(r.passed);
        assert_eq!((r.score, r.weight), (0.8, 2.0));
        assert_eq!(r.reason, "correct");
        a.threshold = Some(0.81);
        assert!(
            !evaluate(&a, "candidate text", &vars, &pool, &cache)
                .await
                .unwrap()
                .passed
        );
        let calls = server.received_requests().await.unwrap();
        assert_eq!(calls.len(), 1);
        let body = String::from_utf8_lossy(&calls[0].body);
        assert!(
            body.contains("mentions Paris")
                && body.contains("candidate text")
                && body.contains("judge")
        );
        drop(cache);
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn invalid_criteria_and_thresholds_never_call_judge() {
        let server = MockServer::start().await;
        let pool = ProviderPool::default();
        for (value, limit) in [
            (json!(null), 0.9),
            (json!("  "), 0.9),
            (json!("grade"), 1.1),
        ] {
            let mut a = rubric(&server);
            a.value = value;
            a.threshold = Some(limit);
            let result = evaluate(&a, "q", &Vars::new(), &pool, &CacheStore::disabled()).await;
            assert!(matches!(result, Err(PrufError::Assertion(_))));
        }
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn failed_judgment_and_invalid_json() {
        let pool = ProviderPool::default();
        for (text, valid) in [
            (r#"{"pass":false,"score":0.9,"reason":"wrong"}"#, true),
            ("bad", false),
            (r#"{"pass":true}"#, false),
            (r#"{"pass":true,"score":2,"reason":"out of range"}"#, false),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("POST"))
                .and(path("/api/chat"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(json!({"message":{"content":text}})),
                )
                .expect(1)
                .mount(&server)
                .await;
            let r = evaluate(
                &rubric(&server),
                "q",
                &Vars::new(),
                &pool,
                &CacheStore::disabled(),
            )
            .await;
            if valid {
                assert!(!r.unwrap().passed);
            } else {
                assert!(matches!(r, Err(PrufError::Assertion(_))));
            }
        }
    }
}
