use crate::PrufError;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey(String);

impl CacheKey {
    pub fn new(
        provider_id: &str,
        model: &str,
        prompt: &str,
        params: &Value,
    ) -> Result<Self, PrufError> {
        todo!()
    }
}

#[derive(Clone)]
pub struct CacheStore {
    db: Option<Arc<redb::Database>>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub entries: u64,
    pub payload_bytes: u64,
}

impl CacheStore {
    pub fn open(path: &Path) -> Result<Self, PrufError> {
        todo!()
    }
    pub fn disabled() -> Self {
        todo!()
    }
    pub fn get(&self, key: &CacheKey) -> Result<Option<Vec<u8>>, PrufError> {
        todo!()
    }
    pub async fn put(&self, key: &CacheKey, payload: Vec<u8>) -> Result<(), PrufError> {
        todo!()
    }
    pub async fn clear(&self) -> Result<(), PrufError> {
        todo!()
    }
    pub fn stats(&self) -> Result<CacheStats, PrufError> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_and_isolated() {
        let params = json!({"temperature":0.2,"options":{"a":1,"b":2}});
        let key = CacheKey::new("ab", "c", "hi", &params).unwrap();
        assert_eq!(key.0.len(), 64);
        assert!(key.0.chars().all(|c| c.is_ascii_hexdigit()));
        let other = json!({"options":{"b":2,"a":1},"temperature":0.2});
        assert_eq!(key, CacheKey::new("ab", "c", "hi", &other).unwrap());
        for (id, model, prompt) in [
            ("a", "bc", "hi"),
            ("ab", "d", "hi"),
            ("ab", "c", "hi "),
            ("x", "c", "hi"),
        ] {
            assert_ne!(key, CacheKey::new(id, model, prompt, &params).unwrap());
        }
        assert_ne!(
            key,
            CacheKey::new("ab", "c", "hi", &json!({"temperature":0.1})).unwrap()
        );
    }

    #[tokio::test]
    async fn persistence_overwrite_clear_and_bypass() {
        let path = std::env::temp_dir().join(format!("pruf-cache-{}.redb", std::process::id()));
        let key = CacheKey::new("p", "m", "q", &Value::Null).unwrap();
        let second = CacheKey::new("p", "m", "q2", &Value::Null).unwrap();
        let store = CacheStore::open(&path).unwrap();
        store.clear().await.unwrap();
        assert_eq!(store.get(&key).unwrap(), None);
        let (a, b) = tokio::join!(store.put(&key, vec![1]), store.put(&second, vec![2]));
        a.unwrap();
        b.unwrap();
        store.put(&key, vec![0, 255]).await.unwrap();
        drop(store);
        let store = CacheStore::open(&path).unwrap();
        assert_eq!(store.get(&key).unwrap(), Some(vec![0, 255]));
        assert_eq!(
            store.stats().unwrap(),
            CacheStats {
                entries: 2,
                payload_bytes: 3
            }
        );
        store.clear().await.unwrap();
        assert_eq!(store.get(&second).unwrap(), None);
        assert_eq!(store.stats().unwrap(), CacheStats::default());
        drop(store);
        std::fs::remove_file(path).unwrap();
        let off = CacheStore::disabled();
        off.put(&key, vec![1]).await.unwrap();
        assert_eq!(off.get(&key).unwrap(), None);
        assert_eq!(off.stats().unwrap(), CacheStats::default());
        off.clear().await.unwrap();
    }
}
