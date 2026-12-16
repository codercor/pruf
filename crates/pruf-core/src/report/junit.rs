use super::EvalReport;
use crate::PrufError;

pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_tags_escaping_and_valid_xml_characters() {
        let mut report = super::super::sample();
        report.results[1].provider.push('\u{1}');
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
        assert!(!xml.contains("<img"));
    }
}
