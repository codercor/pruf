use super::{Assertion, AssertionResult, PrufError};
use serde_json::Value;

pub fn evaluate(assertion: &Assertion, output: &str) -> Result<AssertionResult, PrufError> {
    let weight = resolve_weight(assertion)?;
    match assertion.kind.as_str() {
        "is-json" => {
            let (passed, reason) = match parse_output(output) {
                Ok(_) => (true, "output is valid JSON".to_string()),
                Err(err) => (false, format!("output is not valid JSON: {err}")),
            };
            Ok(AssertionResult {
                kind: assertion.kind.clone(),
                passed,
                score: if passed { 1.0 } else { 0.0 },
                weight,
                reason,
            })
        }
        "json-schema" => {
            if assertion.value.is_null() {
                return Err(PrufError::Assertion(
                    "json-schema requires a schema in `value`".into(),
                ));
            }
            let validator = jsonschema::options()
                .with_retriever(NoExternalRefs)
                .build(&assertion.value)
                .map_err(|err| PrufError::Assertion(format!("invalid JSON schema: {err}")))?;
            let instance = match parse_output(output) {
                Ok(value) => value,
                Err(err) => {
                    return Ok(AssertionResult {
                        kind: assertion.kind.clone(),
                        passed: false,
                        score: 0.0,
                        weight,
                        reason: format!("output is not valid JSON: {err}"),
                    });
                }
            };
            let (passed, reason) = match validator.validate(&instance) {
                Ok(()) => (true, "output matches the JSON schema".to_string()),
                Err(err) => (false, format!("schema validation failed: {err}")),
            };
            Ok(AssertionResult {
                kind: assertion.kind.clone(),
                passed,
                score: if passed { 1.0 } else { 0.0 },
                weight,
                reason,
            })
        }
        other => Err(PrufError::Assertion(format!(
            "unsupported assertion type `{other}`"
        ))),
    }
}

fn resolve_weight(assertion: &Assertion) -> Result<f64, PrufError> {
    let weight = assertion.weight.unwrap_or(1.0);
    if !weight.is_finite() || weight < 0.0 {
        return Err(PrufError::Assertion(format!(
            "assertion `{}` has invalid weight {weight}",
            assertion.kind
        )));
    }
    Ok(weight)
}

struct NoExternalRefs;

impl jsonschema::Retrieve for NoExternalRefs {
    fn retrieve(
        &self,
        uri: &jsonschema::Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err(format!("refusing to fetch external schema reference {uri}").into())
    }
}

fn parse_output(output: &str) -> Result<Value, String> {
    serde_json::from_str(strip_code_fence(output)).map_err(|err| err.to_string())
}

fn strip_code_fence(output: &str) -> &str {
    let trimmed = output.trim();
    if trimmed.starts_with("```") && trimmed.ends_with("```") && trimmed.len() >= 6 {
        let inner = &trimmed[3..trimmed.len() - 3];
        if let Some(newline) = inner.find('\n') {
            return inner[newline + 1..].trim();
        }
        return "";
    }
    trimmed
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
    fn internal_schema_references_work() {
        let a=serde_json::from_value(json!({"type":"json-schema","value":{"$defs":{"n":{"type":"integer"}},"$ref":"#/$defs/n"}})).unwrap();
        assert!(evaluate(&a, "1").unwrap().passed);
        assert!(!evaluate(&a, "false").unwrap().passed);
    }

    #[tokio::test]
    async fn schema_cannot_fetch_remote_resources() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(0)
            .mount(&server)
            .await;
        let a = serde_json::from_value(
            json!({"type":"json-schema","value":{"$ref":format!("{}/s",server.uri())}}),
        )
        .unwrap();
        assert!(matches!(evaluate(&a, "{}"), Err(PrufError::Assertion(_))));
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
