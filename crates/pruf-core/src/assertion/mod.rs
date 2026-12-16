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
    todo!()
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
