//! `pruf-core` — Pure library crate for the `pruf` LLM evaluation engine.
//!
//! Strictly free of CLI / terminal UI dependencies (`clap`, `indicatif`,
//! `comfy-table`, `owo-colors`). Business logic is implemented milestone by
//! milestone according to `ROADMAP.md` and `ARCHITECTURE.md`.

pub mod assertion;
pub mod cache;
pub mod config;
pub mod error;
pub mod provider;
pub mod report;
pub mod runner;
pub mod template;
pub use error::{PrufError, UnsupportedFieldWarning};

/// Crate version string derived from Cargo package metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_non_empty() {
        assert!(!VERSION.is_empty());
    }
}
