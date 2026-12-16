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
                    "output {} expected {expected:?}",
                    if passed { "equals" } else { "does not equal" }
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
                    "{} {expected:?} in output",
                    if passed { "found" } else { "missing" }
                ),
            )
        }
        "contains-any" => {
            let expected = render_string_list(&assertion.value, vars)?;
            let matched: Vec<&str> = expected
                .iter()
                .filter(|needle| response.output.contains(*needle))
                .map(String::as_str)
                .collect();
            (
                !matched.is_empty(),
                if matched.is_empty() {
                    format!("none of {expected:?} found in output")
                } else {
                    format!("matched {matched:?} of expected alternatives")
                },
            )
        }
        "contains-all" => {
            let expected = render_string_list(&assertion.value, vars)?;
            let missing: Vec<&str> = expected
                .iter()
                .filter(|needle| !response.output.contains(*needle))
                .map(String::as_str)
                .collect();
            (
                missing.is_empty(),
                if missing.is_empty() {
                    "all expected strings found in output".to_string()
                } else {
                    format!("missing {missing:?} from output")
                },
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
                    "regex {pattern:?} {} output",
                    if passed { "matches" } else { "does not match" }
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
        kind: assertion.kind.clone(),
        passed,
        score: if passed { 1.0 } else { 0.0 },
        weight,
        reason,
    })
}

pub fn weighted_score(results: &[AssertionResult]) -> f64 {
    let max_weight = results
        .iter()
        .map(|result| result.weight)
        .fold(0.0_f64, f64::max);
    if !max_weight.is_finite() || max_weight <= 0.0 {
        return 1.0;
    }
    let total_weight: f64 = results
        .iter()
        .map(|result| result.weight / max_weight)
        .sum();
    let weighted: f64 = results
        .iter()
        .map(|result| (result.score * result.weight) / max_weight)
        .sum();
    if total_weight == 0.0 {
        return 1.0;
    }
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
            let a = yaml_serde::from_str(yaml).unwrap();
            assert!(
                evaluate(&a, &ProviderResponse::default(), &Vars::new()).is_err(),
                "{yaml}"
            );
        }
    }

    #[test]
    fn weights_are_normalized() {
        let results = [(true, 3.0), (false, 1.0)].map(|(passed, weight)| AssertionResult {
            kind: "equals".into(),
            passed,
            score: if passed { 1.0 } else { 0.0 },
            weight,
            reason: String::new(),
        });
        assert_eq!(weighted_score(&results), 0.75);
        let huge = results.map(|r| AssertionResult {
            weight: f64::MAX,
            ..r
        });
        assert_eq!(weighted_score(&huge), 0.5);
        assert_eq!(weighted_score(&[]), 1.0);
    }
}
