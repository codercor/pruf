use miette::Diagnostic;
use thiserror::Error;

#[derive(Debug, Error, Diagnostic)]
pub enum PrufError {
    #[error("configuration error: {0}")]
    #[diagnostic(code(pruf::config))]
    Config(String),
    #[error("I/O error: {0}")]
    #[diagnostic(code(pruf::io))]
    Io(#[from] std::io::Error),
    #[error("YAML error: {0}")]
    #[diagnostic(code(pruf::yaml))]
    Yaml(#[from] yaml_serde::Error),
    #[error("template error: {0}")]
    #[diagnostic(code(pruf::template))]
    Template(#[from] minijinja::Error),
    #[error("provider error: {message}")]
    #[diagnostic(code(pruf::provider))]
    Provider {
        message: String,
        status: Option<u16>,
        transient: bool,
    },
    #[error("cache error: {0}")]
    #[diagnostic(code(pruf::cache))]
    Cache(String),
    #[error("assertion error: {0}")]
    #[diagnostic(code(pruf::assertion))]
    Assertion(String),
    #[error("report error: {0}")]
    #[diagnostic(code(pruf::report))]
    Report(String),
}

#[derive(Debug, Clone, Error, Diagnostic)]
#[error("unsupported YAML field `{path}`")]
#[diagnostic(code(pruf::unsupported_field), severity(Warning), help("{help}"))]
pub struct UnsupportedFieldWarning {
    pub path: String,
    help: String,
}

impl UnsupportedFieldWarning {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            help: "pruf ignores this unsupported field; remove it from promptfooconfig.yaml to silence this warning. This field is ignored by pruf v0.1.0.".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_identifies_ignored_field_and_suggests_removal() {
        let path = "providers[0].config.extra";
        let w = UnsupportedFieldWarning::new(path);
        assert_eq!(w.path, path);
        assert!(w.to_string().contains(path));
        assert_eq!(w.code().unwrap().to_string(), "pruf::unsupported_field");
        assert_eq!(w.severity(), Some(miette::Severity::Warning));
        let help = w.help().unwrap().to_string().to_lowercase();
        assert!(help.contains("remove") && help.contains("ignored"));
    }

    #[test]
    fn diagnostic_codes_and_context() {
        use PrufError::*;
        for (kind, error) in [
            ("config", Config("empty".into())),
            ("io", std::io::Error::other("missing").into()),
            (
                "yaml",
                yaml_serde::from_str::<Vec<u8>>("[").unwrap_err().into(),
            ),
            (
                "template",
                minijinja::Error::new(minijinja::ErrorKind::SyntaxError, "bad syntax").into(),
            ),
            (
                "provider",
                Provider {
                    message: "401".into(),
                    status: Some(401),
                    transient: false,
                },
            ),
            ("cache", Cache("locked".into())),
            ("assertion", Assertion("invalid regex".into())),
            ("report", Report("invalid format".into())),
        ] {
            assert_eq!(error.code().unwrap().to_string(), format!("pruf::{kind}"));
            assert!(!error.to_string().split_once(": ").unwrap().1.is_empty());
        }
    }
}
