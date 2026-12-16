pub mod html;
pub mod json;
pub mod junit;

use crate::{assertion::AssertionResult, provider::ProviderResponse};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalReport {
    pub description: Option<String>,
    pub results: Vec<EvalRow>,
    pub stats: EvalStats,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalStats {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub errors: usize,
    pub cached: usize,
    pub pass_rate: f64,
    pub total_latency_ms: u64,
    pub total_tokens: u64,
    pub total_cost_usd: f64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalRow {
    pub index: usize,
    pub provider: String,
    pub prompt_index: usize,
    pub test_index: usize,
    pub description: Option<String>,
    pub prompt: String,
    pub response: Option<ProviderResponse>,
    pub cached: bool,
    pub assertions: Vec<AssertionResult>,
    pub passed: bool,
    pub score: f64,
    pub error: Option<String>,
}

#[cfg(test)]
pub(super) fn sample() -> EvalReport {
    let hostile = "</script><img src=x onerror=alert(1)> & \"hi\" '";
    let mut report = EvalReport {
        description: Some(hostile.into()),
        stats: EvalStats {
            total: 3,
            passed: 1,
            failed: 1,
            errors: 1,
            pass_rate: 1.0 / 3.0,
            ..Default::default()
        },
        ..Default::default()
    };
    for i in 0..3 {
        report.results.push(EvalRow {
            index: i,
            test_index: i,
            provider: hostile.into(),
            description: Some(format!("case {i}")),
            prompt: hostile.into(),
            response: Some(ProviderResponse {
                output: hostile.into(),
                latency_ms: 120,
                ..Default::default()
            }),
            assertions: vec![AssertionResult {
                kind: hostile.into(),
                passed: i == 0,
                score: 0.5,
                weight: 1.0,
                reason: hostile.into(),
            }],
            passed: i == 0,
            error: (i == 2).then(|| hostile.into()),
            ..Default::default()
        });
    }
    report
}
