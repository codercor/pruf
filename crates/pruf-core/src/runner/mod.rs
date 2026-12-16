use crate::assertion::deterministic::weighted_score;
use crate::config::schema::TestCase;
use crate::config::{EvalPlanConfig, ResolvedPrompt, ResolvedProvider};
use crate::provider::{ProviderPool, ProviderRequest};
use crate::report::{EvalReport, EvalRow, EvalStats};
use crate::template::render_prompt;
use crate::{PrufError, cache::CacheStore};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tokio::sync::mpsc::Sender;
use tokio::task::JoinSet;

/// Upper bound on `-j` concurrency so a typo cannot spawn an unbounded
/// number of tasks or exhaust the semaphore permit budget.
const MAX_CONCURRENCY: usize = 1024;

#[derive(Debug)]
pub enum EvalEvent {
    JobStarted(usize),
    JobCompleted(usize),
    Warning(crate::UnsupportedFieldWarning),
}

struct JobContext {
    index: usize,
    provider_index: usize,
    prompt_index: usize,
    test_index: usize,
}

struct JobWork {
    provider: ResolvedProvider,
    prompt: ResolvedPrompt,
    test: TestCase,
}

pub async fn run(
    plan: EvalPlanConfig,
    concurrency: usize,
    cache: CacheStore,
    events: Option<Sender<EvalEvent>>,
) -> Result<EvalReport, PrufError> {
    if concurrency == 0 || concurrency > MAX_CONCURRENCY {
        return Err(PrufError::Config(format!(
            "concurrency must be between 1 and {MAX_CONCURRENCY}, got {concurrency}"
        )));
    }
    let EvalPlanConfig {
        description,
        prompts,
        providers,
        tests,
        warnings,
    } = plan;
    for warning in warnings {
        if let Some(sender) = events.as_ref() {
            if sender.send(EvalEvent::Warning(warning)).await.is_err() {
                break;
            }
        }
    }
    let pool = Arc::new(ProviderPool::default());
    let cache = Arc::new(cache);
    let semaphore = Arc::new(Semaphore::new(concurrency));
    let prompt_count = prompts.len();
    let test_count = tests.len();
    let mut contexts = Vec::with_capacity(providers.len() * prompt_count * test_count);
    for provider_index in 0..providers.len() {
        for prompt_index in 0..prompt_count {
            for test_index in 0..test_count {
                contexts.push(JobContext {
                    index: provider_index * prompt_count * test_count
                        + prompt_index * test_count
                        + test_index,
                    provider_index,
                    prompt_index,
                    test_index,
                });
            }
        }
    }
    let total = providers.len() * prompt_count * test_count;
    let mut jobs = JoinSet::new();
    for context in contexts {
        let work = JobWork {
            provider: providers[context.provider_index].clone(),
            prompt: prompts[context.prompt_index].clone(),
            test: tests[context.test_index].clone(),
        };
        jobs.spawn(execute_job(
            context,
            work,
            Arc::clone(&pool),
            Arc::clone(&cache),
            Arc::clone(&semaphore),
            events.clone(),
        ));
    }
    let mut results: Vec<Option<EvalRow>> = (0..total).map(|_| None).collect();
    while let Some(joined) = jobs.join_next().await {
        let row = match joined {
            Ok(row) => row,
            Err(error) => EvalRow {
                index: usize::MAX,
                error: Some(format!("matrix job panicked or was cancelled: {error}")),
                passed: false,
                ..EvalRow::default()
            },
        };
        let index = row.index.min(results.len().saturating_sub(1));
        results[index] = Some(row);
    }
    let results: Vec<EvalRow> = results
        .into_iter()
        .enumerate()
        .map(|(slot, row)| match row {
            Some(row) => row,
            None => EvalRow {
                index: slot,
                error: Some(format!("matrix job {slot} produced no result")),
                passed: false,
                ..EvalRow::default()
            },
        })
        .collect();
    let mut stats = EvalStats {
        total: results.len(),
        ..EvalStats::default()
    };
    for row in &results {
        if row.error.is_some() {
            stats.errors += 1;
        } else if row.passed {
            stats.passed += 1;
        } else {
            stats.failed += 1;
        }
        if row.cached {
            stats.cached += 1;
        }
        if let Some(response) = row.response.as_ref() {
            stats.total_tokens += response.total_tokens;
            stats.total_latency_ms += response.latency_ms;
            stats.total_cost_usd += response.cost_usd.unwrap_or(0.0);
        }
    }
    stats.pass_rate = if stats.total == 0 {
        0.0
    } else {
        stats.passed as f64 / stats.total as f64
    };
    Ok(EvalReport {
        description,
        results,
        stats,
    })
}

async fn execute_job(
    context: JobContext,
    work: JobWork,
    pool: Arc<ProviderPool>,
    cache: Arc<CacheStore>,
    semaphore: Arc<Semaphore>,
    events: Option<Sender<EvalEvent>>,
) -> EvalRow {
    let permit = match semaphore.acquire().await {
        Ok(permit) => permit,
        Err(error) => {
            return failed_row(
                &context,
                &work,
                format!("concurrency semaphore was closed: {error}"),
            );
        }
    };
    if let Some(sender) = events.as_ref() {
        let _ = sender.send(EvalEvent::JobStarted(context.index)).await;
    }
    let row = evaluate_job(&context, &work, &pool, &cache).await;
    if let Some(sender) = events.as_ref() {
        let _ = sender.send(EvalEvent::JobCompleted(context.index)).await;
    }
    drop(permit);
    row
}

async fn evaluate_job(
    context: &JobContext,
    work: &JobWork,
    pool: &ProviderPool,
    cache: &CacheStore,
) -> EvalRow {
    let rendered = match render_prompt(&work.prompt.raw, &work.test.vars) {
        Ok(rendered) => rendered,
        Err(error) => {
            return failed_row(context, work, error.to_string());
        }
    };
    let request = ProviderRequest {
        prompt: rendered.clone(),
    };
    let (response, cached) = match pool.call(&work.provider, &request, cache).await {
        Ok(outcome) => outcome,
        Err(error) => {
            return failed_row(context, work, error.to_string());
        }
    };
    let mut assertions = Vec::with_capacity(work.test.assert.len());
    let mut error = None;
    for assertion in &work.test.assert {
        match crate::assertion::evaluate_assertion(
            assertion,
            &response,
            &work.test.vars,
            pool,
            cache,
        )
        .await
        {
            Ok(result) => assertions.push(result),
            Err(err) => {
                if error.is_none() {
                    error = Some(err.to_string());
                }
            }
        }
    }
    let passed = error.is_none() && assertions.iter().all(|result| result.passed);
    let score = if error.is_some() {
        0.0
    } else {
        weighted_score(&assertions)
    };
    EvalRow {
        index: context.index,
        provider: work
            .provider
            .label
            .clone()
            .unwrap_or_else(|| work.provider.id.clone()),
        prompt_index: context.prompt_index,
        test_index: context.test_index,
        description: work.test.description.clone(),
        prompt: rendered,
        response: Some(response),
        cached,
        assertions,
        passed,
        score,
        error,
    }
}

fn failed_row(context: &JobContext, work: &JobWork, message: String) -> EvalRow {
    EvalRow {
        index: context.index,
        provider: work
            .provider
            .label
            .clone()
            .unwrap_or_else(|| work.provider.id.clone()),
        prompt_index: context.prompt_index,
        test_index: context.test_index,
        description: work.test.description.clone(),
        prompt: work.prompt.raw.clone(),
        response: None,
        cached: false,
        assertions: Vec::new(),
        passed: false,
        score: 0.0,
        error: Some(message),
    }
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
                ResponseTemplate::new(200).set_body_json(json!({"message":{"content":"ok"}})),
            )
            .expect(4)
            .mount(&server)
            .await;
        let r = run(plan(&server), 2, CacheStore::disabled(), None)
            .await
            .unwrap();
        assert_eq!((r.stats.errors, r.stats.failed, r.stats.passed), (4, 2, 2));
        assert!(
            r.results[..4]
                .iter()
                .all(|row| row.error.is_some() && !row.passed)
        );
        assert!(r.results[4..].iter().all(|row| row.error.is_none()));
    }
}
