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
            write_report_exclusive(&html_path, rendered.as_bytes())?;
            Ok(html_path)
        }
        other => Err(PrufError::Report(format!(
            "unsupported report extension: .{other} (expected .json or .html)"
        ))),
    }
}

fn write_report_exclusive(path: &Path, rendered: &[u8]) -> Result<(), PrufError> {
    use std::io::Write;
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => file
            .write_all(rendered)
            .map_err(|e| PrufError::Report(format!("failed to write {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = std::fs::read(path).map_err(|e| {
                PrufError::Report(format!("failed to read {}: {e}", path.display()))
            })?;
            if existing == rendered {
                Ok(())
            } else {
                Err(PrufError::Report(format!(
                    "refusing to overwrite existing file {} with a different report; remove it or choose another output location",
                    path.display()
                )))
            }
        }
        Err(e) => Err(PrufError::Report(format!(
            "failed to create {}: {e}",
            path.display()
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
