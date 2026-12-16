use super::CacheAction;
use pruf_core::PrufError;
use pruf_core::cache::CacheStore;
use std::path::Path;

pub(super) async fn run(action: CacheAction, path: &Path) -> Result<String, PrufError> {
    let store = CacheStore::open(path)?;
    match action {
        CacheAction::Stats => {
            let stats = store.stats()?;
            Ok(format!(
                "cache: {} entries, {} payload bytes ({})",
                stats.entries,
                stats.payload_bytes,
                path.display()
            ))
        }
        CacheAction::Clear => {
            store.clear().await?;
            Ok(format!("cache cleared ({})", path.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pruf_core::cache::CacheStore;

    #[tokio::test]
    async fn reports_empty_store_and_clears() {
        let path = std::env::temp_dir().join(format!("pruf-cli-cache-{}.redb", std::process::id()));
        let stats = run(CacheAction::Stats, &path).await.unwrap();
        assert!(stats.contains('0') && stats.to_lowercase().contains("entries"));
        assert!(
            run(CacheAction::Clear, &path)
                .await
                .unwrap()
                .to_lowercase()
                .contains("clear")
        );
        assert_eq!(CacheStore::open(&path).unwrap().stats().unwrap().entries, 0);
        std::fs::remove_file(path).unwrap();
    }
}
