//! Namespaced JSON cache with an expiration time.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone)]
pub struct JsonCache {
    directory: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Entry<T> {
    namespace: String,
    key: String,
    expires: u64,
    value: T,
}

impl JsonCache {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn path(&self, namespace: &str, key: &str) -> PathBuf {
        let mut hash = DefaultHasher::new();
        (namespace, key).hash(&mut hash);
        self.directory.join(format!("{:016x}.json", hash.finish()))
    }

    pub fn get<T: DeserializeOwned>(
        &self,
        namespace: &str,
        key: &str,
    ) -> std::io::Result<Option<T>> {
        let bytes = match std::fs::read(self.path(namespace, key)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let entry: Entry<T> = serde_json::from_slice(&bytes)?;
        if entry.namespace != namespace || entry.key != key || entry.expires <= now() {
            return Ok(None);
        }
        Ok(Some(entry.value))
    }

    pub fn put<T: Serialize>(
        &self,
        namespace: &str,
        key: &str,
        value: T,
        ttl: Duration,
    ) -> std::io::Result<()> {
        let entry = Entry {
            namespace: namespace.to_owned(),
            key: key.to_owned(),
            expires: now().saturating_add(ttl.as_secs()),
            value,
        };
        std::fs::create_dir_all(&self.directory)?;
        std::fs::write(self.path(namespace, key), serde_json::to_vec(&entry)?)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespaces_and_expiry() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "openstream-cache-test-{}-{}",
            std::process::id(),
            now()
        ));
        let cache = JsonCache::new(directory.clone());
        cache.put("a", "key", "value", Duration::from_secs(60))?;
        assert_eq!(cache.get::<String>("a", "key")?.as_deref(), Some("value"));
        assert!(cache.get::<String>("b", "key")?.is_none());
        cache.put("a", "expired", 1, Duration::ZERO)?;
        assert!(cache.get::<u32>("a", "expired")?.is_none());
        std::fs::remove_dir_all(directory)?;
        Ok(())
    }
}
