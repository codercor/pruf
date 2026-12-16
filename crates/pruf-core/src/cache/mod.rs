use crate::PrufError;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

const CACHE_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("eval_cache");

fn canonicalize(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted = serde_json::Map::new();
            for (k, v) in map {
                sorted.insert(k.clone(), canonicalize(v));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize).collect()),
        other => other.clone(),
    }
}

fn cache_err(source: impl std::fmt::Display) -> PrufError {
    PrufError::Cache(source.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheKey(String);

impl CacheKey {
    pub fn new(
        provider_id: &str,
        model: &str,
        prompt: &str,
        params: &Value,
    ) -> Result<Self, PrufError> {
        let canonical = canonicalize(params);
        let payload = serde_json::json!({
            "provider": provider_id,
            "model": model,
            "prompt": prompt,
            "params": canonical,
        });
        let serialized =
            serde_json::to_vec(&payload).map_err(|err| PrufError::Cache(err.to_string()))?;
        let mut hasher = blake3::Hasher::new();
        hasher.update(&serialized);
        Ok(Self(hasher.finalize().to_hex().to_string()))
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
        let db = Database::create(path).map_err(cache_err)?;
        let write_txn = db.begin_write().map_err(cache_err)?;
        {
            let _table = write_txn.open_table(CACHE_TABLE).map_err(cache_err)?;
        }
        write_txn.commit().map_err(cache_err)?;
        Ok(Self {
            db: Some(Arc::new(db)),
        })
    }
    pub fn disabled() -> Self {
        Self { db: None }
    }
    pub fn get(&self, key: &CacheKey) -> Result<Option<Vec<u8>>, PrufError> {
        let Some(db) = self.db.as_ref() else {
            return Ok(None);
        };
        let read_txn = db.begin_read().map_err(cache_err)?;
        let table = read_txn.open_table(CACHE_TABLE).map_err(cache_err)?;
        let hit = table
            .get(key.0.as_str())
            .map_err(cache_err)?
            .map(|guard| guard.value().to_vec());
        Ok(hit)
    }
    pub async fn put(&self, key: &CacheKey, payload: Vec<u8>) -> Result<(), PrufError> {
        let Some(db) = self.db.clone() else {
            return Ok(());
        };
        let key = key.0.clone();
        tokio::task::spawn_blocking(move || {
            let write_txn = db.begin_write().map_err(cache_err)?;
            {
                let mut table = write_txn.open_table(CACHE_TABLE).map_err(cache_err)?;
                table
                    .insert(key.as_str(), payload.as_slice())
                    .map_err(cache_err)?;
            }
            write_txn.commit().map_err(cache_err)
        })
        .await
        .map_err(|err| PrufError::Cache(err.to_string()))?
    }
    pub async fn clear(&self) -> Result<(), PrufError> {
        let Some(db) = self.db.clone() else {
            return Ok(());
        };
        tokio::task::spawn_blocking(move || {
            let write_txn = db.begin_write().map_err(cache_err)?;
            {
                let mut table = write_txn.open_table(CACHE_TABLE).map_err(cache_err)?;
                table.retain(|_, _| false).map_err(cache_err)?;
            }
            write_txn.commit().map_err(cache_err)
        })
        .await
        .map_err(|err| PrufError::Cache(err.to_string()))?
    }
    pub fn stats(&self) -> Result<CacheStats, PrufError> {
        let Some(db) = self.db.as_ref() else {
            return Ok(CacheStats::default());
        };
        let read_txn = db.begin_read().map_err(cache_err)?;
        let table = read_txn.open_table(CACHE_TABLE).map_err(cache_err)?;
        let mut stats = CacheStats::default();
        for entry in table.iter().map_err(cache_err)? {
            let (_, value) = entry.map_err(cache_err)?;
            stats.entries += 1;
            stats.payload_bytes += value.value().len() as u64;
        }
        Ok(stats)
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
