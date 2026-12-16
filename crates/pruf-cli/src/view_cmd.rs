use pruf_core::PrufError;
use std::path::{Path, PathBuf};

pub(super) fn run(report: &Path) -> Result<PathBuf, PrufError> {
    if !report.is_file() {
        return Err(PrufError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("report file not found: {}", report.display()),
        )));
    }
    let extension = report
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match extension.as_str() {
        "html" => Ok(report.to_path_buf()),
        "json" => {
            let text = std::fs::read_to_string(report)?;
            let parsed = pruf_core::report::json::parse(&text)?;
            let rendered = pruf_core::report::html::render(&parsed)?;
            let html_path = report.with_extension("html");
            std::fs::write(&html_path, rendered)?;
            Ok(html_path)
        }
        other => Err(PrufError::Report(format!(
            "unsupported report extension: .{other} (expected .json or .html)"
        ))),
    }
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
        assert_eq!(html, path.with_extension("html"));
        assert!(std::fs::read_to_string(&html).unwrap().contains("<table"));
        std::fs::write(&html, "original").unwrap();
        assert_eq!(run(&html).unwrap(), html);
        assert_eq!(std::fs::read_to_string(&html).unwrap(), "original");
        std::fs::remove_file(&html).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(run(&html).is_err());
        assert!(run(&path.with_extension("xml")).is_err());
    }
}
