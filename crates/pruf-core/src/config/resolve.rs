use super::file_loader::load_resources;
use super::schema::{
    PromptSpec, PromptfooConfig, ProviderConfig, ProviderSpec, TestCase, TestEntry, TestsSpec,
};
use crate::{PrufError, UnsupportedFieldWarning};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ResolvedPrompt {
    pub id: Option<String>,
    pub label: Option<String>,
    pub raw: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedProvider {
    pub id: String,
    pub label: Option<String>,
    pub config: ProviderConfig,
}

#[derive(Debug)]
pub struct EvalPlanConfig {
    pub description: Option<String>,
    pub prompts: Vec<ResolvedPrompt>,
    pub providers: Vec<ResolvedProvider>,
    pub tests: Vec<TestCase>,
    pub warnings: Vec<UnsupportedFieldWarning>,
}

pub fn resolve(config: PromptfooConfig) -> Result<EvalPlanConfig, PrufError> {
    let warnings = config.warnings();
    let disable_defaults = config.disable_default_asserts;
    let prompts = config
        .prompts
        .iter()
        .map(normalize_prompt)
        .collect::<Result<Vec<_>, _>>()?;
    let mut providers = Vec::new();
    for spec in &config.providers {
        flatten_provider(spec, &mut providers)?;
    }
    let default_test = config.default_test;
    let tests = match config.tests {
        TestsSpec::Omitted => vec![inherit_case(
            TestCase::default(),
            &default_test,
            disable_defaults,
        )],
        TestsSpec::FileRef(reference) => {
            return Err(PrufError::Config(format!(
                "test reference `{reference}` was not resolved to test cases"
            )));
        }
        TestsSpec::List(entries) => {
            let mut cases = Vec::new();
            for entry in entries {
                match entry {
                    TestEntry::Case(case) => {
                        cases.push(inherit_case(case, &default_test, disable_defaults));
                    }
                    TestEntry::FileRef(reference) => {
                        return Err(PrufError::Config(format!(
                            "test reference `{reference}` was not resolved to test cases"
                        )));
                    }
                }
            }
            cases
        }
    };
    if prompts.is_empty() || providers.is_empty() {
        return Err(PrufError::Config(
            "evaluation plan requires at least one prompt and one provider".into(),
        ));
    }
    if tests.is_empty() {
        return Err(PrufError::Config(
            "evaluation plan requires at least one test case".into(),
        ));
    }
    Ok(EvalPlanConfig {
        description: config.description,
        prompts,
        providers,
        tests,
        warnings,
    })
}

pub fn load_config(path: &Path) -> Result<EvalPlanConfig, PrufError> {
    let yaml = std::fs::read_to_string(path)?;
    let mut config = PromptfooConfig::parse(&yaml)?;
    let base_dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    load_resources(&mut config, base_dir)?;
    resolve(config)
}

fn normalize_prompt(spec: &PromptSpec) -> Result<ResolvedPrompt, PrufError> {
    match spec {
        PromptSpec::Inline(text) => Ok(ResolvedPrompt {
            id: None,
            label: None,
            raw: text.clone(),
        }),
        PromptSpec::Object { id, label, raw, .. } => Ok(ResolvedPrompt {
            id: id.clone(),
            label: label.clone(),
            raw: raw.clone(),
        }),
        PromptSpec::Chat(messages) => Ok(ResolvedPrompt {
            id: None,
            label: None,
            raw: serde_json::to_string(messages).map_err(|err| {
                PrufError::Config(format!("failed to serialize chat prompt: {err}"))
            })?,
        }),
    }
}

fn flatten_provider(spec: &ProviderSpec, out: &mut Vec<ResolvedProvider>) -> Result<(), PrufError> {
    match spec {
        ProviderSpec::Id(id) => push_provider(id, None, ProviderConfig::default(), out),
        ProviderSpec::Object { id, body } => {
            push_provider(id, body.label.clone(), body.config.clone(), out)
        }
        ProviderSpec::Mapped(mapping) => {
            for (id, body) in mapping {
                push_provider(id, body.label.clone(), body.config.clone(), out)?;
            }
            Ok(())
        }
    }
}

fn push_provider(
    id: &str,
    label: Option<String>,
    config: ProviderConfig,
    out: &mut Vec<ResolvedProvider>,
) -> Result<(), PrufError> {
    if id.trim().is_empty() {
        return Err(PrufError::Config(
            "provider id must be a non-empty string".into(),
        ));
    }
    out.push(ResolvedProvider {
        id: id.to_string(),
        label,
        config,
    });
    Ok(())
}

fn inherit_case(case: TestCase, default_test: &TestCase, disable_defaults: bool) -> TestCase {
    let TestCase {
        description,
        vars,
        mut assert,
        disable_default_asserts,
        extra,
    } = case;
    let mut merged_vars = default_test.vars.clone();
    merged_vars.extend(vars);
    if !(disable_defaults || disable_default_asserts) {
        assert.extend(default_test.assert.iter().cloned());
    }
    TestCase {
        description: description.or_else(|| default_test.description.clone()),
        vars: merged_vars,
        assert,
        disable_default_asserts,
        extra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn inheritance_and_normalization() {
        let yaml = r#"
description: inherited
providers: [ollama:x, {id: 'openai:chat:g', label: G}, {'anthropic:messages:m': {config: {temperature: 0.7}}}]
prompts: [hello, {id: custom, label: q, raw: '{{x}}'}, [{role: user, content: '{{x}}', unknown: true}]]
defaultTest:
  vars: {x: one, y: three}
  assert: [{type: contains, value: hello}]
tests:
  - vars: {x: two}
    assert: [{type: equals, value: ok}]
  - disableDefaultAsserts: true
    assert: [{type: is-json}]
  - {}
"#;
        let plan = resolve(PromptfooConfig::parse(yaml).unwrap()).unwrap();
        assert_eq!(plan.description.as_deref(), Some("inherited"));
        assert_eq!(plan.prompts[0].raw, "hello");
        assert_eq!(plan.prompts[1].id.as_deref(), Some("custom"));
        assert_eq!(plan.prompts[1].label.as_deref(), Some("q"));
        let chat: serde_json::Value = serde_json::from_str(&plan.prompts[2].raw).unwrap();
        assert_eq!(chat[0]["content"], "{{x}}");
        assert_eq!(plan.providers[0].id, "ollama:x");
        assert_eq!(plan.providers[1].label.as_deref(), Some("G"));
        assert_eq!(plan.providers[2].id, "anthropic:messages:m");
        assert_eq!(plan.providers[2].config.temperature, Some(0.7));
        assert_eq!(plan.warnings.len(), 1);
        assert_eq!(plan.warnings[0].path, "prompts[2][0].unknown");
        let cases = &plan.tests;
        assert_eq!(cases[0].vars["x"], "two");
        assert_eq!(cases[0].vars["y"], "three");
        assert_eq!(cases[0].assert.len(), 2);
        assert_eq!(cases[0].assert[0].kind, "equals");
        assert_eq!(cases[0].assert[1].kind, "contains");
        assert_eq!(cases[1].assert.len(), 1);
        assert_eq!(cases[1].assert[0].kind, "is-json");
        assert_eq!(cases[1].vars["x"], "one");
        assert_eq!(cases[2].assert[0].kind, "contains");
        let disabled = resolve(
            PromptfooConfig::parse(&format!("{yaml}\ndisableDefaultAsserts: true")).unwrap(),
        )
        .unwrap();
        assert_eq!(disabled.tests[0].assert.len(), 1);
        assert!(disabled.tests[2].assert.is_empty());
    }

    #[test]
    fn resolves_files_before_inheriting_and_collecting_warnings() {
        let dir = std::env::temp_dir().join(format!("pruf-load-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("p.txt"), "{{x}}").unwrap();
        fs::write(dir.join("tests.json"), r#"[{"unknown":1}]"#).unwrap();
        let path = dir.join("promptfooconfig.yaml");
        fs::write(&path,"prompts: [file://p.txt]\nproviders: [ollama:x]\ndefaultTest: {vars: {x: hi}}\ntests: file://tests.json").unwrap();
        let plan = load_config(&path).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(plan.tests[0].vars["x"], "hi");
        assert_eq!(plan.prompts[0].raw, "{{x}}");
        assert_eq!(plan.warnings[0].path, "tests[0].unknown");
    }

    #[test]
    fn omitted_tests_yield_one_case_and_unresolved_files_are_errors() {
        let yaml = "prompts: [hi]\nproviders: [ollama:x]\ndefaultTest: {vars: {x: hi}}";
        let plan = resolve(PromptfooConfig::parse(yaml).unwrap()).unwrap();
        assert_eq!(plan.tests.len(), 1);
        assert_eq!(plan.tests[0].vars["x"], "hi");
        let raw = PromptfooConfig::parse(&format!("{yaml}\ntests: file://a.csv")).unwrap();
        assert!(resolve(raw).is_err());
    }
}
