use super::schema::{PromptfooConfig, ProviderConfig, TestCase};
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
    todo!()
}

pub fn load_config(path: &Path) -> Result<EvalPlanConfig, PrufError> {
    todo!()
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
