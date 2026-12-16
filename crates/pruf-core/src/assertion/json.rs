use super::{Assertion, AssertionResult, PrufError};

pub fn evaluate(assertion: &Assertion, output: &str) -> Result<AssertionResult, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assertion::{CacheStore, ProviderPool, ProviderResponse, Vars, evaluate_assertion};
    use serde_json::json;

    #[tokio::test]
    async fn full_json_and_negation_preserve_weight() {
        for (kind, text, expected) in [
            ("is-json", "null", true),
            ("is-json", "[1,2]", true),
            ("is-json", "```json\n{\"x\":1}\n```", true),
            ("is-json", "```\n[]\n```", true),
            ("is-json", "prefix {}", false),
            ("is-json", "{", false),
            ("not-is-json", "bad", true),
            ("not-is-json", "{}", false),
        ] {
            let a = serde_json::from_value(json!({"type":kind,"weight":0.5})).unwrap();
            let response = ProviderResponse {
                output: text.into(),
                ..Default::default()
            };
            let result = evaluate_assertion(
                &a,
                &response,
                &Vars::new(),
                &ProviderPool::default(),
                &CacheStore::disabled(),
            )
            .await
            .unwrap();
            assert_eq!(result.passed, expected, "{text}");
            assert_eq!(result.score, if expected { 1.0 } else { 0.0 });
            assert_eq!(result.weight, 0.5);
            assert!(!result.reason.is_empty());
        }
    }

    #[test]
    fn schema_violations_fail_and_bad_schemas_error() {
        let mut a:Assertion=serde_json::from_value(json!({"type":"json-schema","value":{"type":"object","required":["x"],"properties":{"x":{"type":"integer"}}}})).unwrap();
        assert!(evaluate(&a, r#"{"x":1}"#).unwrap().passed);
        for text in ["{}", "invalid", r#"{"x":"no"}"#] {
            let r = evaluate(&a, text).unwrap();
            assert!(!r.passed);
            assert!(!r.reason.is_empty());
        }
        a.value = json!({"type":"not-a-type"});
        assert!(evaluate(&a, "{}").is_err());
    }
}
