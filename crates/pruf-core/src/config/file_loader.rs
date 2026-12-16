use super::schema::{Assertion, PromptSpec, PromptfooConfig, TestCase, TestEntry, TestsSpec};
use crate::PrufError;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const FILE_PREFIX: &str = "file://";

pub fn load_resources(config: &mut PromptfooConfig, base_dir: &Path) -> Result<(), PrufError> {
    for prompt in &mut config.prompts {
        match prompt {
            PromptSpec::Inline(text) => expand_prompt_text(text, base_dir)?,
            PromptSpec::Object { raw, .. } => expand_prompt_text(raw, base_dir)?,
            PromptSpec::Chat(_) => {}
        }
    }
    expand_case(&mut config.default_test, base_dir)?;
    expand_tests_spec(&mut config.tests, base_dir)?;
    Ok(())
}

fn expand_prompt_text(text: &mut String, base_dir: &Path) -> Result<(), PrufError> {
    if !text.starts_with(FILE_PREFIX) {
        return Ok(());
    }
    let (content, extension) = load_resource(base_dir, text, &["txt", "json"])?;
    if extension == "json" {
        serde_json::from_str::<Value>(&content).map_err(|err| {
            PrufError::Config(format!("malformed JSON in resource `{text}`: {err}"))
        })?;
    }
    *text = content;
    Ok(())
}

fn expand_tests_spec(spec: &mut TestsSpec, base_dir: &Path) -> Result<(), PrufError> {
    match spec {
        TestsSpec::Omitted => Ok(()),
        TestsSpec::FileRef(reference) => {
            let entries = load_test_entries(base_dir, reference)?;
            *spec = TestsSpec::List(entries);
            Ok(())
        }
        TestsSpec::List(entries) => {
            let mut expanded = Vec::new();
            for entry in std::mem::take(entries) {
                match entry {
                    TestEntry::Case(mut case) => {
                        expand_case(&mut case, base_dir)?;
                        expanded.push(TestEntry::Case(case));
                    }
                    TestEntry::FileRef(reference) => {
                        expanded.extend(load_test_entries(base_dir, &reference)?);
                    }
                }
            }
            *entries = expanded;
            Ok(())
        }
    }
}

fn expand_case(case: &mut TestCase, base_dir: &Path) -> Result<(), PrufError> {
    for assertion in &mut case.assert {
        expand_assertion(assertion, base_dir)?;
    }
    Ok(())
}

fn expand_assertion(assertion: &mut Assertion, base_dir: &Path) -> Result<(), PrufError> {
    let base_kind = assertion
        .kind
        .strip_prefix("not-")
        .unwrap_or(assertion.kind.as_str());
    if base_kind != "json-schema" {
        return Ok(());
    }
    if let Value::String(reference) = &assertion.value {
        if reference.starts_with(FILE_PREFIX) {
            let (content, _) = load_resource(base_dir, reference, &["json"])?;
            let schema = serde_json::from_str::<Value>(&content).map_err(|err| {
                PrufError::Config(format!("malformed JSON in resource `{reference}`: {err}"))
            })?;
            assertion.value = schema;
        }
    }
    Ok(())
}

fn load_resource(
    base_dir: &Path,
    reference: &str,
    allowed_extensions: &[&str],
) -> Result<(String, String), PrufError> {
    let Some(relative) = reference.strip_prefix(FILE_PREFIX) else {
        return Err(PrufError::Config(format!(
            "resource `{reference}` must use the `{FILE_PREFIX}` scheme"
        )));
    };
    if relative.is_empty() || relative.starts_with('/') || relative.contains("://") {
        return Err(PrufError::Config(format!(
            "resource `{reference}` must be a local path relative to the config"
        )));
    }
    let path = base_dir.join(relative);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !allowed_extensions.contains(&extension.as_str()) {
        return Err(PrufError::Config(format!(
            "unsupported extension `.{extension}` for resource `{reference}`; expected one of {allowed_extensions:?}"
        )));
    }
    let content = std::fs::read_to_string(&path)
        .map_err(|err| PrufError::Config(format!("cannot read resource `{reference}`: {err}")))?;
    Ok((content, extension))
}

fn load_test_entries(base_dir: &Path, reference: &str) -> Result<Vec<TestEntry>, PrufError> {
    let (content, extension) = load_resource(base_dir, reference, &["json", "jsonl", "csv"])?;
    let cases = match extension.as_str() {
        "json" => parse_json_tests(&content, reference)?,
        "jsonl" => parse_jsonl_tests(&content, reference)?,
        "csv" => parse_csv_tests(&content, reference)?,
        _ => {
            return Err(PrufError::Config(format!(
                "unsupported tests resource `{reference}`"
            )));
        }
    };
    let mut cases = cases;
    for case in &mut cases {
        expand_case(case, base_dir)?;
    }
    Ok(cases.into_iter().map(TestEntry::Case).collect())
}

fn parse_json_tests(content: &str, reference: &str) -> Result<Vec<TestCase>, PrufError> {
    let value: Value = serde_json::from_str(content).map_err(|err| {
        PrufError::Config(format!("malformed JSON in resource `{reference}`: {err}"))
    })?;
    let Value::Array(items) = value else {
        return Err(PrufError::Config(format!(
            "resource `{reference}` must contain a JSON array of test case objects"
        )));
    };
    let mut cases = Vec::new();
    for item in items {
        if !item.is_object() {
            return Err(PrufError::Config(format!(
                "test entries in resource `{reference}` must be JSON objects"
            )));
        }
        cases.push(json_object_to_case(item, reference)?);
    }
    Ok(cases)
}

fn json_object_to_case(value: Value, reference: &str) -> Result<TestCase, PrufError> {
    serde_json::from_value(value).map_err(|err| {
        PrufError::Config(format!(
            "invalid test case in resource `{reference}`: {err}"
        ))
    })
}

fn parse_jsonl_tests(content: &str, reference: &str) -> Result<Vec<TestCase>, PrufError> {
    let mut cases = Vec::new();
    for (index, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let line_number = index + 1;
        let value: Value = serde_json::from_str(line).map_err(|err| {
            PrufError::Config(format!(
                "malformed JSON on line {line_number} of resource `{reference}`: {err}"
            ))
        })?;
        if !value.is_object() {
            return Err(PrufError::Config(format!(
                "line {line_number} of resource `{reference}` must be a JSON object"
            )));
        }
        cases.push(json_object_to_case(value, reference)?);
    }
    Ok(cases)
}

fn parse_csv_tests(content: &str, reference: &str) -> Result<Vec<TestCase>, PrufError> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(content.as_bytes());
    let headers = reader
        .headers()
        .map_err(|err| {
            PrufError::Config(format!("malformed CSV in resource `{reference}`: {err}"))
        })?
        .clone();
    let mut cases = Vec::new();
    for result in reader.records() {
        let record = result.map_err(|err| {
            PrufError::Config(format!("malformed CSV in resource `{reference}`: {err}"))
        })?;
        let mut case = TestCase::default();
        for (index, header) in headers.iter().enumerate() {
            let cell = record.get(index).unwrap_or_default();
            match header {
                "__description" => {
                    if !cell.is_empty() {
                        case.description = Some(cell.to_string());
                    }
                }
                "__expected" => {
                    if !cell.is_empty() {
                        case.assert.push(equals_assertion(cell));
                    }
                }
                name => {
                    case.vars
                        .insert(name.to_string(), Value::String(cell.to_string()));
                }
            }
        }
        cases.push(case);
    }
    Ok(cases)
}

fn equals_assertion(expected: &str) -> Assertion {
    Assertion {
        kind: "equals".to_string(),
        value: Value::String(expected.to_string()),
        threshold: None,
        weight: None,
        provider: None,
        extra: BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::schema::{PromptSpec, TestEntry, TestsSpec};
    use super::*;
    use std::fs;

    fn fixture(tests: &str) -> PromptfooConfig {
        yaml_serde::from_str(&format!(
            "providers: [ollama:x]\nprompts: [inline]\ntests: {tests}"
        ))
        .unwrap()
    }

    #[test]
    fn expands_in_order_including_chat_csv_and_schemas() {
        let dir = std::env::temp_dir().join(format!("pruf-resources-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (name, text) in [
            ("p.txt", "Hello {{who}}\n"),
            ("p.json", r#"[{"role":"user","content":"{{who}}"}]"#),
            ("schema.json", r#"{"type":"integer"}"#),
            (
                "a.json",
                r#"[{"vars":{"n":1},"extra":1,"assert":[{"type":"not-json-schema","value":"file://schema.json"}]}]"#,
            ),
            ("b.jsonl", "{\"vars\":{\"n\":2}}\n\n{\"vars\":{\"n\":3}}\n"),
            (
                "c.csv",
                "who,__description,__expected\n\"Alice, Jr\",first,hello\nBob,second,\n",
            ),
        ] {
            fs::write(dir.join(name), text).unwrap();
        }
        let mut cfg = fixture("[{}, file://a.json, file://b.jsonl, file://c.csv]");
        cfg.prompts.push(PromptSpec::Inline("file://p.txt".into()));
        cfg.prompts
            .push(yaml_serde::from_str("{label: chat, raw: file://p.json}").unwrap());
        cfg.default_test =
            yaml_serde::from_str("assert: [{type: json-schema, value: file://schema.json}]")
                .unwrap();
        load_resources(&mut cfg, &dir).unwrap();
        let mut single = fixture("file://c.csv");
        load_resources(&mut single, &dir).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert!(matches!(single.tests,TestsSpec::List(ref entries) if entries.len()==2));
        assert!(matches!(&cfg.prompts[1],PromptSpec::Inline(s) if s=="Hello {{who}}\n"));
        let PromptSpec::Object { raw, label, .. } = &cfg.prompts[2] else {
            panic!()
        };
        assert_eq!(label.as_deref(), Some("chat"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(raw).unwrap()[0]["role"],
            "user"
        );
        assert_eq!(cfg.default_test.assert[0].value["type"], "integer");
        let TestsSpec::List(entries) = cfg.tests else {
            panic!()
        };
        let cases: Vec<_> = entries
            .into_iter()
            .map(|e| match e {
                TestEntry::Case(t) => t,
                _ => panic!(),
            })
            .collect();
        assert_eq!(cases.len(), 6);
        for i in [1, 2, 3] {
            assert_eq!(cases[i].vars["n"], i);
        }
        assert!(cases[1].extra.contains_key("extra"));
        assert_eq!(cases[1].assert[0].value["type"], "integer");
        assert_eq!(cases[4].vars.len(), 1);
        assert_eq!(cases[4].vars["who"], "Alice, Jr");
        assert_eq!(cases[4].description.as_deref(), Some("first"));
        assert_eq!(cases[4].assert[0].kind, "equals");
        assert_eq!(cases[4].assert[0].value, "hello");
        assert!(cases[5].assert.is_empty());
    }

    #[test]
    fn rejects_invalid_test_shapes_with_source_context() {
        let dir = std::env::temp_dir().join(format!("pruf-invalid-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (name, data) in [
            ("object.json", "{}"),
            ("nested.json", "[[{}]]"),
            ("rows.jsonl", "{}\n\n[]"),
        ] {
            fs::write(dir.join(name), data).unwrap();
            let err = load_resources(&mut fixture(&format!("file://{name}")), &dir)
                .unwrap_err()
                .to_string();
            assert!(err.contains(name), "{err}");
            if name.ends_with("jsonl") {
                assert!(err.contains('3'), "{err}");
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_resources_include_path() {
        for file in ["missing-pruf.json", "unsupported-pruf.zip"] {
            let mut cfg = fixture(&format!("file://{file}"));
            let err = load_resources(&mut cfg, &std::env::temp_dir()).unwrap_err();
            assert!(err.to_string().contains(file), "{err}");
        }
    }
}
