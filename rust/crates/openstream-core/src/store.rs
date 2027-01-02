//! On-disk store for installed recipe extensions.

use crate::atomic::write_atomic;
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const SEEDED_FILE: &str = ".seeded";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallMeta {
    pub source_url: Option<String>,
    pub installed_at: u64,
    pub content_hash: String,
}

pub struct ExtensionStore {
    root: PathBuf,
}

impl ExtensionStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn directory(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn manifest_path(&self, id: &str) -> PathBuf {
        self.directory(id).join("manifest.json")
    }

    fn previous_path(&self, id: &str) -> PathBuf {
        self.directory(id).join("previous.json")
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.directory(id).join("meta.json")
    }

    pub fn has_previous(&self, id: &str) -> bool {
        self.previous_path(id).is_file()
    }

    pub fn write_manifest(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        write_atomic(&self.manifest_path(id), bytes)
    }

    pub fn read_manifest(&self, id: &str) -> io::Result<String> {
        std::fs::read_to_string(self.manifest_path(id))
    }

    pub fn write_previous(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        write_atomic(&self.previous_path(id), bytes)
    }

    pub fn read_previous(&self, id: &str) -> io::Result<String> {
        std::fs::read_to_string(self.previous_path(id))
    }

    pub fn remove_previous(&self, id: &str) -> io::Result<()> {
        match std::fs::remove_file(self.previous_path(id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub fn write_meta(&self, id: &str, meta: &InstallMeta) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(meta).map_err(io::Error::other)?;
        write_atomic(&self.meta_path(id), &bytes)
    }

    pub fn read_meta(&self, id: &str) -> Option<InstallMeta> {
        let bytes = std::fs::read(self.meta_path(id)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn remove(&self, id: &str) -> io::Result<()> {
        match std::fs::remove_dir_all(self.directory(id)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Installed extensions that have a manifest file on disk.
    pub fn installed_ids(&self) -> io::Result<Vec<String>> {
        let entries = match std::fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with('.') || !entry.path().is_dir() {
                continue;
            }
            if entry.path().join("manifest.json").is_file() {
                ids.push(name.to_owned());
            }
        }
        ids.sort();
        Ok(ids)
    }

    pub fn seeded(&self) -> Vec<String> {
        std::fs::read(self.root.join(SEEDED_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn write_seeded(&self, ids: &[String]) -> io::Result<()> {
        let bytes = serde_json::to_vec(ids).map_err(io::Error::other)?;
        write_atomic(&self.root.join(SEEDED_FILE), &bytes)
    }
}

pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

pub fn content_hash(bytes: &[u8], url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
