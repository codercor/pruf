use crate::PrufError;
use crate::config::schema::Vars;

pub fn render(template: &str, vars: &Vars) -> Result<String, PrufError> {
    todo!()
}
pub fn render_prompt(raw: &str, vars: &Vars) -> Result<String, PrufError> {
    todo!()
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
