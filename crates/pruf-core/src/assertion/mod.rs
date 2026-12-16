pub mod deterministic;
pub mod json;
pub mod rubric;

use crate::PrufError;
use crate::cache::CacheStore;
use crate::config::schema::{Assertion, Vars};
use crate::provider::{ProviderPool, ProviderResponse};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssertionResult {
    #[serde(rename = "type", default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    pub passed: bool,
    pub score: f64,
    pub weight: f64,
    pub reason: String,
}

pub async fn evaluate_assertion(
    assertion: &Assertion,
    response: &ProviderResponse,
    vars: &Vars,
    pool: &ProviderPool,
    cache: &CacheStore,
) -> Result<AssertionResult, PrufError> {
    let weight = assertion.weight.unwrap_or(1.0);
    if !weight.is_finite() || weight < 0.0 {
        return Err(PrufError::Assertion(format!(
            "assertion `{}` has invalid weight {weight}",
            assertion.kind
        )));
    }
    let negated = assertion.kind.strip_prefix("not-");
    let mut result = match negated {
        Some(base) => {
            let mut inner = assertion.clone();
            inner.kind = base.to_string();
            dispatch(&inner, response, vars, pool, cache).await?
        }
        None => dispatch(assertion, response, vars, pool, cache).await?,
    };
    if negated.is_some() {
        result.kind.clone_from(&assertion.kind);
        result.passed = !result.passed;
        result.score = 1.0 - result.score;
        result.reason = format!("negated `{}`: {}", assertion.kind, result.reason);
    }
    result.weight = weight;
    Ok(result)
}

async fn dispatch(
    assertion: &Assertion,
    response: &ProviderResponse,
    vars: &Vars,
    pool: &ProviderPool,
    cache: &CacheStore,
) -> Result<AssertionResult, PrufError> {
    match assertion.kind.as_str() {
        "is-json" | "json-schema" => json::evaluate(assertion, &response.output),
        "llm-rubric" => rubric::evaluate(assertion, &response.output, vars, pool, cache).await,
        _ => deterministic::evaluate(assertion, response, vars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn dispatch_negates_string_and_numeric_scores_without_swallowing_errors() {
        let response = ProviderResponse {
            output: "Hi".into(),
            latency_ms: 15,
            ..Default::default()
        };
        for (yaml, expected) in [
            ("{type: not-contains, value: H}", false),
            ("{type: not-regex, value: '^x'}", true),
            ("{type: not-equals, value: Hi}", false),
            ("{type: not-latency, threshold: 10}", true),
        ] {
            let a: Assertion = yaml_serde::from_str(yaml).unwrap();
            let r = evaluate_assertion(
                &a,
                &response,
                &Vars::new(),
                &ProviderPool::default(),
                &CacheStore::disabled(),
            )
            .await
            .unwrap();
            assert_eq!(r.kind, a.kind);
            assert_eq!(r.passed, expected);
            assert_eq!(r.score, if expected { 1.0 } else { 0.0 });
        }
        for yaml in ["{type: not-regex, value: '['}", "{type: not-unknown}"] {
            let a: Assertion = yaml_serde::from_str(yaml).unwrap();
            assert!(
                evaluate_assertion(
                    &a,
                    &response,
                    &Vars::new(),
                    &ProviderPool::default(),
                    &CacheStore::disabled()
                )
                .await
                .is_err()
            );
        }
    }
}
