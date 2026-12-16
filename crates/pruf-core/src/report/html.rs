use super::EvalReport;
use crate::PrufError;

pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn self_contained_safe_inspectable_report() {
        let html = render(&super::super::sample()).unwrap();
        let lower = html.to_lowercase();
        for marker in [
            "<!doctype html",
            "<style",
            "<script",
            "<table",
            "<details",
            "<summary",
            "type=\"search\"",
            "pass",
            "fail",
            "case 1",
            "assertion",
            "prompt",
            "output",
        ] {
            assert!(lower.contains(marker), "{marker}");
        }
        for bad in [
            "<img",
            "<script src=",
            "<link rel=\"stylesheet\"",
            "</script><img",
            "innerhtml",
            "https://",
            "http://",
        ] {
            assert!(!lower.contains(bad), "{bad}");
        }
        assert!(html.contains("&lt;") || html.contains("\\u003c"));
        assert!(render(&EvalReport::default()).unwrap().contains("<table"));
    }
}
