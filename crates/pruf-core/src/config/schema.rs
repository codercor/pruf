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
    #[serde(alias = "requestsPerSecond")]
    pub rate_limit_rps: Option<std::num::NonZeroU32>,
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
        let config: Self = yaml_serde::from_str(yaml)?;
        if config.prompts.is_empty() {
            return Err(PrufError::Config(
                "at least one entry in `prompts` is required".into(),
            ));
        }
        if config.providers.is_empty() {
            return Err(PrufError::Config(
                "at least one entry in `providers` is required".into(),
            ));
        }
        if let TestsSpec::FileRef(reference) = &config.tests {
            ensure_file_reference(reference)?;
        }
        if let TestsSpec::List(entries) = &config.tests {
            for entry in entries {
                if let TestEntry::FileRef(reference) = entry {
                    ensure_file_reference(reference)?;
                }
            }
        }
        for (index, prompt) in config.prompts.iter().enumerate() {
            if let PromptSpec::Chat(messages) = prompt {
                ensure_chat(index, messages)?;
            }
        }
        Ok(config)
    }

    pub fn unsupported_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();
        push_extra_keys(&mut paths, "", &self.extra);
        for (index, prompt) in self.prompts.iter().enumerate() {
            let prefix = format!("prompts[{index}]");
            match prompt {
                PromptSpec::Inline(_) => {}
                PromptSpec::Object { extra, .. } => {
                    push_extra_keys(&mut paths, &prefix, extra);
                }
                PromptSpec::Chat(messages) => {
                    for (message_index, message) in messages.iter().enumerate() {
                        if let Value::Object(fields) = message {
                            for key in fields.keys() {
                                if !matches!(key.as_str(), "role" | "content" | "name") {
                                    paths.push(format!("{prefix}[{message_index}].{key}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        for (index, provider) in self.providers.iter().enumerate() {
            collect_provider_paths(&mut paths, provider, &format!("providers[{index}]"));
        }
        collect_test_case_paths(&mut paths, &self.default_test, "defaultTest");
        if let TestsSpec::List(entries) = &self.tests {
            for (index, entry) in entries.iter().enumerate() {
                if let TestEntry::Case(test_case) = entry {
                    collect_test_case_paths(&mut paths, test_case, &format!("tests[{index}]"));
                }
            }
        }
        paths
    }

    pub fn warnings(&self) -> Vec<UnsupportedFieldWarning> {
        self.unsupported_paths()
            .into_iter()
            .map(UnsupportedFieldWarning::new)
            .collect()
    }
}

fn ensure_file_reference(reference: &str) -> Result<(), PrufError> {
    if reference.starts_with("file://") {
        Ok(())
    } else {
        Err(PrufError::Config(format!(
            "test reference `{reference}` must use the `file://` scheme"
        )))
    }
}

fn ensure_chat(prompt_index: usize, messages: &[Value]) -> Result<(), PrufError> {
    if messages.is_empty() {
        return Err(PrufError::Config(format!(
            "chat prompt prompts[{prompt_index}] must contain at least one message"
        )));
    }
    for (message_index, message) in messages.iter().enumerate() {
        let Some(fields) = message.as_object() else {
            return Err(PrufError::Config(format!(
                "chat prompt prompts[{prompt_index}] message {message_index} must be a mapping with `role` and `content`"
            )));
        };
        let role = fields
            .get("role")
            .ok_or_else(|| chat_message_error(prompt_index, message_index))?;
        if !role.is_string() {
            return Err(chat_message_error(prompt_index, message_index));
        }
        let content = fields
            .get("content")
            .ok_or_else(|| chat_message_error(prompt_index, message_index))?;
        if !content.is_string() {
            return Err(chat_message_error(prompt_index, message_index));
        }
    }
    Ok(())
}

fn chat_message_error(prompt_index: usize, message_index: usize) -> PrufError {
    PrufError::Config(format!(
        "chat prompt prompts[{prompt_index}] message {message_index} must be a mapping with string `role` and `content`"
    ))
}

fn push_extra_keys(paths: &mut Vec<String>, prefix: &str, extra: &Extra) {
    for key in extra.keys() {
        if prefix.is_empty() {
            paths.push(key.clone());
        } else {
            paths.push(format!("{prefix}.{key}"));
        }
    }
}

fn collect_provider_paths(paths: &mut Vec<String>, provider: &ProviderSpec, prefix: &str) {
    match provider {
        ProviderSpec::Id(_) => {}
        ProviderSpec::Object { body, .. } => {
            collect_provider_body_paths(paths, body, prefix);
        }
        ProviderSpec::Mapped(mapping) => {
            for (provider_id, body) in mapping {
                collect_provider_body_paths(paths, body, &format!("{prefix}.{provider_id}"));
            }
        }
    }
}

fn collect_provider_body_paths(paths: &mut Vec<String>, body: &ProviderMapBody, prefix: &str) {
    push_extra_keys(paths, prefix, &body.extra);
    push_extra_keys(paths, &format!("{prefix}.config"), &body.config.extra);
}

fn collect_test_case_paths(paths: &mut Vec<String>, test_case: &TestCase, prefix: &str) {
    push_extra_keys(paths, prefix, &test_case.extra);
    for (assertion_index, assertion) in test_case.assert.iter().enumerate() {
        let assertion_prefix = format!("{prefix}.assert[{assertion_index}]");
        push_extra_keys(paths, &assertion_prefix, &assertion.extra);
        if let Some(provider) = &assertion.provider {
            collect_provider_paths(paths, provider, &format!("{assertion_prefix}.provider"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_rate_limit_is_optional_and_positive() {
        assert_eq!(ProviderConfig::default().rate_limit_rps, None);
        for key in ["rateLimitRps", "requestsPerSecond"] {
            let config: ProviderConfig = yaml_serde::from_str(&format!("{key}: 7")).unwrap();
            assert_eq!(config.rate_limit_rps.unwrap().get(), 7);
            assert!(yaml_serde::from_str::<ProviderConfig>(&format!("{key}: 0")).is_err());
        }
    }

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
