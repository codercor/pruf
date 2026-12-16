use super::{Assertion, AssertionResult, ProviderResponse, PrufError, Vars};

pub fn evaluate(
    assertion: &Assertion,
    response: &ProviderResponse,
    vars: &Vars,
) -> Result<AssertionResult, PrufError> {
    todo!()
}

pub fn weighted_score(results: &[AssertionResult]) -> f64 {
    todo!()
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
