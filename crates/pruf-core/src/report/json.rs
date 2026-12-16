use super::EvalReport;
use crate::PrufError;

pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    todo!()
}

pub fn parse(text: &str) -> Result<EvalReport, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_invalid_report() {
        let report = super::super::sample();
        let text = render(&report).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["stats"]["errors"], 1);
        assert_eq!(v["results"][0]["passed"], true);
        assert_eq!(
            serde_json::to_value(parse(&text).unwrap()).unwrap(),
            serde_json::to_value(report).unwrap()
        );
        assert!(matches!(parse("{}"), Err(PrufError::Report(_))));
    }
}
