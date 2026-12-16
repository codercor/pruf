use crate::{PrufError, UnsupportedFieldWarning};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub type Extra = BTreeMap<String, yaml_serde::Value>;
pub type Vars = BTreeMap<String, Value>;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptfooConfig {
    pub description: Option<String>,
    pub prompts: Vec<PromptSpec>,
    pub providers: Vec<ProviderSpec>,
    #[serde(default)]
    pub tests: TestsSpec,
    #[serde(default)]
    pub default_test: TestCase,
    #[serde(default)]
    pub disable_default_asserts: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum PromptSpec {
    Inline(String),
    Object {
        id: Option<String>,
        label: Option<String>,
        raw: String,
        #[serde(flatten)]
        extra: Extra,
    },
    Chat(Vec<Value>),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ProviderSpec {
    Id(String),
    Object {
        id: String,
        #[serde(flatten)]
        body: Box<ProviderMapBody>,
    },
    Mapped(BTreeMap<String, ProviderMapBody>),
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProviderMapBody {
    pub label: Option<String>,
    #[serde(default)]
    pub config: ProviderConfig,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Default, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub api_base_url: Option<String>,
    pub api_key_envar: Option<String>,
    pub temperature: Option<f64>,
    #[serde(alias = "max_tokens")]
    pub max_tokens: Option<u32>,
    #[serde(alias = "response_format")]
    pub response_format: Option<Value>,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Deserialize, Default)]
#[serde(untagged)]
pub enum TestsSpec {
    List(Vec<TestEntry>),
    FileRef(String),
    #[default]
    Omitted,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TestEntry {
    Case(TestCase),
    FileRef(String),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TestCase {
    pub description: Option<String>,
    pub vars: Vars,
    pub assert: Vec<Assertion>,
    pub disable_default_asserts: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Assertion {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub value: Value,
    pub threshold: Option<f64>,
    pub weight: Option<f64>,
    pub provider: Option<ProviderSpec>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl PromptfooConfig {
    pub fn parse(yaml: &str) -> Result<Self, PrufError> {
        todo!()
    }
    pub fn unsupported_paths(&self) -> Vec<String> {
        todo!()
    }
    pub fn warnings(&self) -> Vec<UnsupportedFieldWarning> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MIXED: &str = r#"
description: multilingual
prompts: ['{{name}}', {raw: hello, label: hi, typo: 1}, [{role: user, content: ok}]]
providers:
  - ollama:x
  - id: openai:chat:g
    mystery: true
    config: {apiBaseUrl: http://localhost, max_tokens: 12, unknownOption: 1}
  - "anthropic:messages:m": {label: A, odd: true, config: {extraParam: 2}}
disableDefaultAsserts: true
defaultTest:
  vars: {city: {name: Paris}}
  noise: false
  assert: [{type: equals, value: ok, unsupported: 0}]
tests:
  - file://a.csv
  - vars: {nested: [true, 2]}
    disableDefaultAsserts: true
    strange: 2
    assert:
      - type: llm-rubric
        provider: {id: 'ollama:y', config: {other: 3}}
        bad: yes
unexpected: true
"#;

    #[test]
    fn mixed_forms_and_precise_paths() {
        let cfg = PromptfooConfig::parse(MIXED).unwrap();
        assert_eq!(cfg.description.as_deref(), Some("multilingual"));
        assert!(cfg.disable_default_asserts);
        assert_eq!(cfg.default_test.vars["city"]["name"], "Paris");
        assert!(matches!(
            &cfg.prompts[..],
            [
                PromptSpec::Inline(_),
                PromptSpec::Object { .. },
                PromptSpec::Chat(_)
            ]
        ));
        let [
            ProviderSpec::Id(_),
            ProviderSpec::Object { body, .. },
            ProviderSpec::Mapped(_),
        ] = &cfg.providers[..]
        else {
            panic!()
        };
        assert_eq!(body.config.max_tokens, Some(12));
        assert_eq!(
            body.config.api_base_url.as_deref(),
            Some("http://localhost")
        );
        let TestsSpec::List(entries) = &cfg.tests else {
            panic!()
        };
        let TestEntry::Case(case) = &entries[1] else {
            panic!()
        };
        assert!(case.disable_default_asserts);
        assert_eq!(case.vars["nested"][0], true);
        let mut paths = cfg.unsupported_paths();
        paths.sort();
        assert_eq!(
            paths,
            [
                "defaultTest.assert[0].unsupported",
                "defaultTest.noise",
                "prompts[1].typo",
                "providers[1].config.unknownOption",
                "providers[1].mystery",
                "providers[2].anthropic:messages:m.config.extraParam",
                "providers[2].anthropic:messages:m.odd",
                "tests[1].assert[0].bad",
                "tests[1].assert[0].provider.config.other",
                "tests[1].strange",
                "unexpected"
            ]
        );
    }

    #[test]
    fn chat_warnings_use_yaml_indices_and_reject_invalid_messages() {
        let parse = |chat: &str| {
            PromptfooConfig::parse(&format!("providers: [ollama:x]\nprompts: [{chat}]"))
        };
        let cfg = parse("[{role: user, content: hi, typo: true}]").unwrap();
        let warnings = cfg.warnings();
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].path, "prompts[0][0].typo");
        for chat in ["[]", "[{role: user, content: 42}]", "[{content: hi}]"] {
            assert!(parse(chat).is_err(), "{chat}");
        }
    }

    #[test]
    fn files_and_invalid_input() {
        let cfg =
            PromptfooConfig::parse("providers: [ollama:x]\nprompts: [ok]\ntests: file://a.csv")
                .unwrap();
        assert!(matches!(cfg.tests, TestsSpec::FileRef(_)));
        assert!(cfg.warnings().is_empty());
        for yaml in [
            "[",
            "{}",
            "prompts: []\nproviders: [x]",
            "prompts: [q]\nproviders: []",
            "prompts: [q]\nproviders: [x]\ntests: invalid",
        ] {
            assert!(PromptfooConfig::parse(yaml).is_err(), "{yaml}");
        }
    }
}
