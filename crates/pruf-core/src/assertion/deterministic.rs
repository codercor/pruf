use super::{Assertion, AssertionResult, ProviderResponse, PrufError, Vars};
use crate::template::render;
use regex::Regex;
use serde_json::Value;

pub fn evaluate(
    assertion: &Assertion,
    response: &ProviderResponse,
    vars: &Vars,
) -> Result<AssertionResult, PrufError> {
    let weight = weight_of(assertion)?;
    let (passed, reason) = match assertion.kind.as_str() {
        "equals" => {
            let expected = render_string(&assertion.value, vars)?;
            let passed = response.output == expected;
            (
                passed,
                format!(
                    "{} expected {expected:?}, got {:?}",
                    if passed {
                        "output equals"
                    } else {
                        "output differs from"
                    },
                    response.output
                ),
            )
        }
        "contains" | "icontains" => {
            let expected = render_string(&assertion.value, vars)?;
            let passed = if assertion.kind == "contains" {
                response.output.contains(&expected)
            } else {
                response
                    .output
                    .to_lowercase()
                    .contains(&expected.to_lowercase())
            };
            (
                passed,
                format!(
                    "{} {expected:?} in {:?}",
                    if passed { "found" } else { "missing" },
                    response.output
                ),
            )
        }
        "contains-any" | "contains-all" => {
            let expected = render_string_list(&assertion.value, vars)?;
            let any = assertion.kind == "contains-any";
            let passed = if any {
                expected
                    .iter()
                    .any(|needle| response.output.contains(needle))
            } else {
                expected
                    .iter()
                    .all(|needle| response.output.contains(needle))
            };
            (
                passed,
                format!(
                    "{} of {expected:?} found in {:?}",
                    if any { "any" } else { "all" },
                    response.output
                ),
            )
        }
        "regex" => {
            let pattern = render_string(&assertion.value, vars)?;
            let regex = Regex::new(&pattern).map_err(|error| {
                PrufError::Assertion(format!("invalid regex {pattern:?}: {error}"))
            })?;
            let passed = regex.is_match(&response.output);
            (
                passed,
                format!(
                    "regex {pattern:?} {} {:?}",
                    if passed { "matches" } else { "does not match" },
                    response.output
                ),
            )
        }
        "latency" => {
            let limit = threshold_of(assertion)?;
            let passed = (response.latency_ms as f64) <= limit;
            (
                passed,
                format!(
                    "latency {}ms is {} limit {limit}ms",
                    response.latency_ms,
                    if passed { "within" } else { "above" }
                ),
            )
        }
        "cost" => {
            let limit = threshold_of(assertion)?;
            let cost = response.cost_usd.ok_or_else(|| {
                PrufError::Assertion("cost assertion requires a response with known cost".into())
            })?;
            let passed = cost <= limit;
            (
                passed,
                format!(
                    "cost ${cost} is {} limit ${limit}",
                    if passed { "within" } else { "above" }
                ),
            )
        }
        other => {
            return Err(PrufError::Assertion(format!(
                "unsupported assertion type {other:?}"
            )));
        }
    };
    Ok(AssertionResult {
        passed,
        score: if passed { 1.0 } else { 0.0 },
        weight,
        reason,
    })
}

pub fn weighted_score(results: &[AssertionResult]) -> f64 {
    let total_weight: f64 = results.iter().map(|result| result.weight).sum();
    if !total_weight.is_finite() || total_weight == 0.0 {
        return 1.0;
    }
    let weighted: f64 = results
        .iter()
        .map(|result| result.score * result.weight)
        .sum();
    weighted / total_weight
}

fn weight_of(assertion: &Assertion) -> Result<f64, PrufError> {
    let weight = assertion.weight.unwrap_or(1.0);
    if !weight.is_finite() || weight < 0.0 {
        return Err(PrufError::Assertion(format!(
            "invalid weight {weight}: must be finite and non-negative"
        )));
    }
    Ok(weight)
}

fn threshold_of(assertion: &Assertion) -> Result<f64, PrufError> {
    let limit = assertion
        .threshold
        .ok_or_else(|| PrufError::Assertion("numeric assertion requires a `threshold`".into()))?;
    if !limit.is_finite() {
        return Err(PrufError::Assertion(format!(
            "invalid threshold {limit}: must be finite"
        )));
    }
    Ok(limit)
}

fn render_string(value: &Value, vars: &Vars) -> Result<String, PrufError> {
    match value {
        Value::String(raw) => render(raw, vars),
        _ => Err(PrufError::Assertion(
            "`value` must be a string for this assertion".into(),
        )),
    }
}

fn render_string_list(value: &Value, vars: &Vars) -> Result<Vec<String>, PrufError> {
    match value {
        Value::Array(elements) => elements
            .iter()
            .map(|element| render_string(element, vars))
            .collect(),
        _ => Err(PrufError::Assertion(
            "`value` must be a list of strings for this assertion".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn strings_lists_templates_regex_and_metric_boundaries() {
        let vars = Vars::from([("name".into(), json!("Ada"))]);
        let response = ProviderResponse {
            output: "Hi Ada".into(),
            latency_ms: 20,
            cost_usd: Some(0.01),
            ..Default::default()
        };
        for (kind, value, threshold, expected) in [
            ("equals", json!("Hi {{name}}"), None, true),
            ("equals", json!("hi Ada"), None, false),
            ("contains", json!("hi"), None, false),
            ("contains", json!("{{name}}"), None, true),
            ("icontains", json!("aDA"), None, true),
            ("contains-any", json!(["x", "{{name}}"]), None, true),
            ("contains-any", json!(["x", "y"]), None, false),
            ("contains-all", json!(["Hi", "{{name}}"]), None, true),
            ("contains-all", json!(["Hi", "bye"]), None, false),
            ("regex", json!("^Hi {{name}}$"), None, true),
            ("regex", json!("^Ada$"), None, false),
            ("latency", json!(null), Some(20.0), true),
            ("latency", json!(null), Some(19.0), false),
            ("cost", json!(null), Some(0.01), true),
            ("cost", json!(null), Some(0.009), false),
        ] {
            let a = serde_json::from_value(
                json!({"type":kind,"value":value,"threshold":threshold,"weight":2.0}),
            )
            .unwrap();
            let r = evaluate(&a, &response, &vars).unwrap();
            assert_eq!(r.passed, expected, "{kind}");
            assert_eq!(r.score, if expected { 1.0 } else { 0.0 });
            assert_eq!(r.weight, 2.0);
            assert!(!r.reason.is_empty());
        }
    }

    #[test]
    fn malformed_assertions_and_unknown_cost_are_errors() {
        for yaml in [
            "{type: regex, value: '['}",
            "{type: unknown}",
            "{type: latency}",
            "{type: cost, threshold: 1}",
            "{type: contains-any, value: a}",
            "{type: equals, value: x, weight: -1}",
        ] {
            let a: Assertion = yaml_serde::from_str(yaml).unwrap();
            assert!(
                evaluate(&a, &ProviderResponse::default(), &Vars::new()).is_err(),
                "{yaml}"
            );
        }
    }

    #[test]
    fn weights_are_normalized() {
        let results = [(true, 3.0), (false, 1.0)].map(|(passed, weight)| AssertionResult {
            passed,
            score: if passed { 1.0 } else { 0.0 },
            weight,
            reason: String::new(),
        });
        assert_eq!(weighted_score(&results), 0.75);
        assert_eq!(weighted_score(&[]), 1.0);
    }
}
