use super::schema::PromptfooConfig;
use crate::PrufError;
use std::path::Path;

pub fn load_resources(config: &mut PromptfooConfig, base_dir: &Path) -> Result<(), PrufError> {
    todo!()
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
