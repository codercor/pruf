use super::EvalReport;
use crate::PrufError;
use std::fmt::Write as _;

fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(ch),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

fn seconds(ms: u64) -> String {
    format!("{:.3}", ms as f64 / 1000.0)
}

pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    let mut failures = 0usize;
    let mut errors = 0usize;
    let mut cases = String::new();

    for row in &report.results {
        let base_name = match row.description.as_deref() {
            Some(d) => format!("case {} - {}", row.test_index, d),
            None => format!("case {}", row.test_index),
        };
        let name = escape_xml(&format!(
            "{base_name} [prompt {} #{}]",
            row.prompt_index, row.index
        ));
        let classname = escape_xml(&row.provider);
        let time = seconds(
            row.response
                .as_ref()
                .map(|r| r.latency_ms)
                .unwrap_or_default(),
        );

        let mut body = String::new();
        if let Some(err) = row.error.as_deref() {
            errors += 1;
            let msg = escape_xml(&format!("error: {err}"));
            let _ = writeln!(
                body,
                r#"      <error message="Runtime error">{msg}</error>"#
            );
        } else if !row.passed {
            failures += 1;
            let reasons: Vec<String> = row
                .assertions
                .iter()
                .filter(|a| !a.passed)
                .map(|a| a.reason.clone())
                .collect();
            let msg = escape_xml(&reasons.join("; "));
            let _ = writeln!(
                body,
                r#"      <failure message="Assertion failure">{msg}</failure>"#
            );
        }

        let _ = writeln!(
            cases,
            r#"    <testcase name="{name}" classname="{classname}" time="{time}">"#
        );
        cases.push_str(&body);
        cases.push_str("    </testcase>\n");
    }

    let suite_name = report
        .description
        .as_deref()
        .map(escape_xml)
        .unwrap_or_else(|| "pruf evaluation".to_string());
    let counts = report.stats.total.to_string();
    let failures = failures.to_string();
    let errors = errors.to_string();
    let time = seconds(report.stats.total_latency_ms);

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        r#"<testsuites name="{suite_name}" tests="{counts}" failures="{failures}" errors="{errors}" time="{time}">"#
    );
    let _ = writeln!(
        out,
        r#"  <testsuite name="{suite_name}" tests="{counts}" failures="{failures}" errors="{errors}" time="{time}">"#
    );
    out.push_str(&cases);
    out.push_str("  </testsuite>\n</testsuites>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_tags_escaping_and_valid_xml_characters() {
        let mut report = super::super::sample();
        report.results[1].provider.push('\u{1}');
        report.results[1].provider.push_str("\u{fffe}\u{ffff}東京");
        let xml = render(&report).unwrap();
        for tag in [
            "<testsuites",
            "<testsuite ",
            "</testsuite>",
            "</testsuites>",
            "tests=\"3\"",
            "failures=\"1\"",
            "errors=\"1\"",
            "&lt;",
            "&amp;",
            "&quot;",
        ] {
            assert!(xml.contains(tag), "{tag} in {xml}");
        }
        assert_eq!(xml.matches("<testcase").count(), 3);
        assert_eq!(xml.matches("<failure").count(), 1);
        assert_eq!(xml.matches("<error").count(), 1);
        assert!(!xml.contains('\u{1}'));
        assert!(!xml.contains(['\u{fffe}', '\u{ffff}']));
        assert!(xml.contains("東京"));
        assert!(!xml.contains("<img"));
    }
}
