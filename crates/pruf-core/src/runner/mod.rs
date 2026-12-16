use crate::{PrufError, cache::CacheStore, config::EvalPlanConfig, report::EvalReport};
use tokio::sync::mpsc::Sender;

#[derive(Debug)]
pub enum EvalEvent {
    JobStarted(usize),
    JobCompleted(usize),
    Warning(crate::UnsupportedFieldWarning),
}

pub async fn run(
    plan: EvalPlanConfig,
    concurrency: usize,
    cache: CacheStore,
    events: Option<Sender<EvalEvent>>,
) -> Result<EvalReport, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{resolve, schema::PromptfooConfig};
    use serde_json::json;
    use std::time::Duration;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, method, path},
    };

    fn plan(server: &MockServer) -> EvalPlanConfig {
        let yaml = r#"
description: matrix
unknown: unused
providers:
  - id: ollama:a
    config: {apiBaseUrl: URL}
  - id: ollama:b
    config: {apiBaseUrl: URL}
prompts: ['one {{name}}','two {{name}}']
tests:
  - vars: {name: Ada}
    assert: [{type: equals, value: ok}]
  - vars: {name: Joe}
    assert: [{type: equals, value: no}, {type: contains, value: o, weight: 3}]
"#
        .replace("URL", &server.uri());
        resolve(PromptfooConfig::parse(&yaml).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn bounded_ordered_matrix_events_and_cache() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/chat"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(Duration::from_millis(50))
                    .set_body_json(json!({
                        "message":{"content":"ok"},"prompt_eval_count":2,"eval_count":1
                    })),
            )
            .expect(8)
            .mount(&server)
            .await;
        let file = std::env::temp_dir().join(format!("pruf-matrix-{}.redb", std::process::id()));
        let cache = CacheStore::open(&file).unwrap();
        cache.clear().await.unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::channel(2);
        let task = tokio::spawn(run(plan(&server), 2, cache.clone(), Some(tx)));
        let mut running = std::collections::BTreeSet::new();
        let (mut peak, mut done, mut warnings) = (0, 0, 0);
        while let Some(event) = rx.recv().await {
            match event {
                EvalEvent::JobStarted(i) => {
                    assert!(running.insert(i));
                    peak = peak.max(running.len());
                }
                EvalEvent::JobCompleted(i) => {
                    assert!(running.remove(&i));
                    done += 1;
                }
                EvalEvent::Warning(w) => {
                    assert_eq!(w.path, "unknown");
                    warnings += 1;
                }
            }
        }
        let report = task.await.unwrap().unwrap();
        assert_eq!((peak, done, warnings), (2, 8, 1));
        assert_eq!(report.description.as_deref(), Some("matrix"));
        let s = report.stats;
        assert_eq!(
            (s.total, s.passed, s.failed, s.errors, s.cached),
            (8, 4, 4, 0, 0)
        );
        assert_eq!(s.total_tokens, 24);
        assert_eq!(s.pass_rate, 0.5);
        assert!(s.total_latency_ms >= 300);
        assert_eq!(report.results.len(), 8);
        for (i, row) in report.results.iter().enumerate() {
            assert_eq!(row.index, i);
            assert_eq!(row.provider, ["ollama:a", "ollama:b"][i / 4]);
            assert_eq!((row.prompt_index, row.test_index), (i / 2 % 2, i % 2));
            assert_eq!(
                row.prompt,
                ["one Ada", "one Joe", "two Ada", "two Joe"][i % 4]
            );
            assert_eq!(row.score, if i % 2 == 0 { 1.0 } else { 0.75 });
            assert_eq!(row.passed, i % 2 == 0);
        }
        let cached = run(plan(&server), 3, cache, None).await.unwrap();
        assert_eq!(cached.stats.cached, 8);
        assert!(cached.results.iter().all(|row| row.cached));
        assert_eq!(cached.stats.passed, 4);
        std::fs::remove_file(file).unwrap();
    }

    #[tokio::test]
    async fn provider_failures_are_isolated_and_zero_parallelism_is_invalid() {
        let server = MockServer::start().await;
        assert!(matches!(
            run(plan(&server), 0, CacheStore::disabled(), None).await,
            Err(PrufError::Config(_))
        ));
        Mock::given(method("POST"))
            .and(body_partial_json(json!({"model":"a"})))
            .respond_with(ResponseTemplate::new(401))
            .expect(4)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_partial_json(json!({"model":"b"})))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"message":{"content":"ok"},"eval_count":u64::MAX})),
            )
            .expect(4)
            .mount(&server)
            .await;
        let r = run(plan(&server), 2, CacheStore::disabled(), None)
            .await
            .unwrap();
        assert_eq!((r.stats.errors, r.stats.failed, r.stats.passed), (4, 2, 2));
        assert_eq!(r.stats.total_tokens, u64::MAX);
        assert_eq!(r.results[0].prompt, "one Ada");
        assert!(
            r.results[..4]
                .iter()
                .all(|row| row.error.is_some() && !row.passed)
        );
        assert!(r.results[4..].iter().all(|row| row.error.is_none()));
    }

    #[tokio::test]
    async fn runner_dispatches_negated_rubric_to_distinct_judge() {
        let server = MockServer::start().await;
        let verdict = json!({"pass":false,"score":0.25,"reason":"missing reference"});
        for (model, content) in [
            ("candidate", "sample".to_string()),
            ("judge", verdict.to_string()),
        ] {
            Mock::given(method("POST"))
                .and(path("/api/chat"))
                .and(body_partial_json(json!({"model": model})))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"message":{"content":content}})),
                )
                .expect(1)
                .mount(&server)
                .await;
        }
        let yaml = r#"
prompts: [hi]
providers: [{id: 'ollama:candidate', config: {apiBaseUrl: URL}}]
tests:
  - assert:
      - type: not-llm-rubric
        value: includes reference
        provider: {id: 'ollama:judge', config: {apiBaseUrl: URL}}
"#
        .replace("URL", &server.uri());
        let cfg = resolve(PromptfooConfig::parse(&yaml).unwrap()).unwrap();
        let report = run(cfg, 1, CacheStore::disabled(), None).await.unwrap();
        assert_eq!(report.stats.passed, 1);
        assert_eq!(report.results[0].score, 0.75);
    }
}
