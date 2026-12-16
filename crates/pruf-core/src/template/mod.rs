use minijinja::value::{Serde, Value as JinjaValue};
use minijinja::{Environment, Error as JinjaError, ErrorKind, UndefinedBehavior};
use serde::Serialize as _;
use serde_json::{Serializer, Value, ser::PrettyFormatter};

use crate::PrufError;
use crate::config::schema::Vars;

/// Upper bound applied to the `dump` filter's indent width so huge widths
/// cannot blow up memory or formatting time.
const MAX_DUMP_INDENT: usize = 32;

fn dump_filter(value: JinjaValue, indent: Option<u64>) -> Result<String, JinjaError> {
    let to_json = |indent: Option<String>| -> Result<String, JinjaError> {
        match indent {
            Some(spaces) => {
                let mut out = Vec::new();
                let mut ser = Serializer::with_formatter(
                    &mut out,
                    PrettyFormatter::with_indent(spaces.as_bytes()),
                );
                value
                    .serialize(&mut ser)
                    .map_err(|err| JinjaError::new(ErrorKind::InvalidOperation, err.to_string()))?;
                String::from_utf8(out)
                    .map_err(|err| JinjaError::new(ErrorKind::InvalidOperation, err.to_string()))
            }
            None => serde_json::to_string(&value)
                .map_err(|err| JinjaError::new(ErrorKind::InvalidOperation, err.to_string())),
        }
    };
    match indent {
        Some(width) if width > 0 => {
            let bounded = (width as usize).min(MAX_DUMP_INDENT);
            to_json(Some(" ".repeat(bounded)))
        }
        _ => to_json(None),
    }
}

fn build_environment<'env>() -> Environment<'env> {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Lenient);
    env.add_filter("dump", dump_filter);
    env
}

pub fn render(template: &str, vars: &Vars) -> Result<String, PrufError> {
    let env = build_environment();
    let value = JinjaValue::from(Serde(vars));
    env.render_str(template, value).map_err(PrufError::from)
}

/// An object element of a chat array: must carry string `role` and `content`
/// fields.
fn is_chat_message(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            matches!(map.get("role"), Some(Value::String(_)))
                && matches!(map.get("content"), Some(Value::String(_)))
        }
        _ => false,
    }
}

pub fn render_prompt(raw: &str, vars: &Vars) -> Result<String, PrufError> {
    let mut parsed: Option<Value> = serde_json::from_str(raw).ok();
    let is_chat = match parsed.as_ref() {
        Some(Value::Array(elements)) => {
            !elements.is_empty() && elements.iter().all(is_chat_message)
        }
        _ => false,
    };
    if is_chat {
        if let Some(Value::Array(elements)) = parsed.as_mut() {
            for message in elements.iter_mut() {
                let Value::Object(map) = message else {
                    continue;
                };
                let Some(Value::String(content)) = map.get("content") else {
                    continue;
                };
                let rendered_content = render(content, vars)?;
                map.insert("content".into(), Value::String(rendered_content));
            }
        }
        if let Some(chat) = parsed {
            return serde_json::to_string(&chat).map_err(|err| {
                PrufError::Template(JinjaError::new(
                    ErrorKind::InvalidOperation,
                    err.to_string(),
                ))
            });
        }
    }
    render(raw, vars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn nested_lenient_and_indented_dump() {
        let vars = Vars::from([("data".into(), json!({"list":[true,2],"name":"Jo"}))]);
        assert_eq!(
            render("{{data.name}}:{{missing}}:{{data.list|dump}}", &vars).unwrap(),
            "Jo::[true,2]"
        );
        assert_eq!(
            render("{{data.list|dump(2)}}", &vars).unwrap(),
            "[\n  true,\n  2\n]"
        );
        assert_eq!(
            render("{{data.list|dump(4)}}", &vars).unwrap(),
            "[\n    true,\n    2\n]"
        );
        assert!(matches!(render("{{", &vars), Err(PrufError::Template(_))));
        assert_eq!(render_prompt("Hi {{data.name}}", &vars).unwrap(), "Hi Jo");
    }

    #[test]
    fn render_chat_preserving_framing() {
        let text = "\"}\n\\hello";
        let vars = Vars::from([("message".into(), json!(text))]);
        let raw = r#"[{"role":"system","content":"ok"},{"role":"user","content":"{{message}}","name":"x"}]"#;
        let chat: Value = serde_json::from_str(&render_prompt(raw, &vars).unwrap()).unwrap();
        assert_eq!(
            chat,
            json!([{"role":"system","content":"ok"},{"role":"user","content":text,"name":"x"}])
        );
        assert_eq!(render_prompt("[1,2]", &vars).unwrap(), "[1,2]");
        let vars = Vars::from([("user".into(), json!("Ada"))]);
        let raw = r#"[{"content":"ok","name":"{{user}}"}]"#;
        assert_eq!(
            render_prompt(raw, &vars).unwrap(),
            raw.replace("{{user}}", "Ada")
        );
    }
}
