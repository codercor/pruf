use pruf_core::PrufError;
use std::path::{Path, PathBuf};

pub(super) fn run(report: &Path) -> Result<PathBuf, PrufError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_json_and_preserves_html() {
        let path = std::env::temp_dir().join(format!("pruf-view-{}.json", std::process::id()));
        std::fs::write(
            &path,
            pruf_core::report::json::render(&Default::default()).unwrap(),
        )
        .unwrap();
        let html = run(&path).unwrap();
        assert_eq!(run(&path).unwrap(), html);
        assert_eq!(html, path.with_extension("html"));
        assert!(std::fs::read_to_string(&html).unwrap().contains("<table"));
        std::fs::write(&html, "original").unwrap();
        assert!(matches!(run(&path), Err(PrufError::Report(_))));
        assert_eq!(run(&html).unwrap(), html);
        assert_eq!(std::fs::read_to_string(&html).unwrap(), "original");
        std::fs::remove_file(&html).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(run(&html).is_err());
        assert!(run(&path.with_extension("xml")).is_err());
    }
}
