//! Unified extension registry, installation, removal and updates.

use crate::{
    api::{ExtError, Extension, ExtensionManifest, recipe::RecipeManifest},
    config::{AppPaths, Config, ExtensionState},
    http::{DocumentsFactory, HttpsClient},
    recipe::{ManifestCompatibilityError, RecipeExtension, load_manifest},
    runtime::Runtime,
    store::{ExtensionStore, InstallMeta, content_hash, now_seconds},
};
use semver::Version;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum ManagerError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),
    #[error("incompatible recipe version: {0}")]
    Incompatible(String),
    #[error("extension is already installed: {0}")]
    Duplicate(String),
    #[error("extension conflicts with a built-in: {0}")]
    Conflict(String),
    #[error("built-in extension cannot be changed: {0}")]
    BuiltinImmutable(String),
    #[error("extension not found: {0}")]
    NotFound(String),
    #[error("missing required extensions: {0}")]
    MissingRequires(String),
    #[error("no update available: {0}")]
    NoUpdate(String),
    #[error("no previous version to roll back to: {0}")]
    NoRollback(String),
    #[error("update cancelled: {0}")]
    Cancelled(String),
    #[error("storage error: {0}")]
    Storage(String),
}

impl ManagerError {
    /// Stable machine-readable error code for the UI layer.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidUrl(_) => "invalid_url",
            Self::Network(_) => "unreachable",
            Self::InvalidManifest(_) => "invalid_manifest",
            Self::Incompatible(_) => "incompatible_version",
            Self::Duplicate(_) => "duplicate",
            Self::Conflict(_) => "conflict",
            Self::BuiltinImmutable(_) => "builtin_immutable",
            Self::NotFound(_) => "not_found",
            Self::MissingRequires(_) => "missing_requires",
            Self::NoUpdate(_) => "no_update",
            Self::NoRollback(_) => "no_rollback",
            Self::Cancelled(_) => "cancelled",
            Self::Storage(_) => "storage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionKind {
    Builtin,
    Recipe,
}

#[derive(Debug, Clone)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: Version,
    pub monogram: Option<String>,
    pub kind: ExtensionKind,
    pub enabled: bool,
    pub selected: bool,
    pub source_url: Option<String>,
    pub update_url: Option<String>,
    pub missing_requires: Vec<String>,
    pub update_available: Option<Version>,
    pub has_previous: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub id: String,
    pub current: Version,
    pub available: Version,
}

pub struct ExtensionManager {
    runtime: Runtime,
    app_version: Version,
    fetcher: HttpsClient,
    documents: Arc<dyn DocumentsFactory>,
    store: ExtensionStore,
    builtins: BTreeSet<String>,
    update_available: BTreeMap<String, Version>,
}

impl ExtensionManager {
    /// Build the registry from compiled built-ins, seeded embedded recipes and installed recipes.
    pub fn open(
        config: Config,
        paths: AppPaths,
        app_version: Version,
        embedded_recipes: &[&str],
        builtins: &[&dyn Extension],
        fetcher: HttpsClient,
        documents: Arc<dyn DocumentsFactory>,
    ) -> Result<Self, ManagerError> {
        let store = ExtensionStore::new(paths.data.join("extensions"));
        let mut manager = Self {
            runtime: Runtime::new(config, paths),
            app_version,
            fetcher,
            documents,
            store,
            builtins: BTreeSet::new(),
            update_available: BTreeMap::new(),
        };
        for extension in builtins {
            let id = extension.manifest().id.clone();
            manager
                .runtime
                .register(*extension)
                .map_err(|error| ManagerError::InvalidManifest(error.to_string()))?;
            manager.builtins.insert(id);
        }
        manager.load_installed()?;
        manager.seed_embedded(embedded_recipes)?;
        Ok(manager)
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    pub fn runtime_mut(&mut self) -> &mut Runtime {
        &mut self.runtime
    }

    pub fn list(&self) -> Vec<ExtensionInfo> {
        self.runtime
            .extensions()
            .map(|(manifest, state)| self.info_for(manifest, state))
            .collect()
    }

    pub fn info(&self, id: &str) -> Option<ExtensionInfo> {
        let manifest = self.runtime.manifest(id)?;
        let state = self
            .runtime
            .config
            .extension_states
            .get(id)
            .copied()
            .unwrap_or_default();
        Some(self.info_for(manifest, state))
    }

    fn info_for(&self, manifest: &ExtensionManifest, state: ExtensionState) -> ExtensionInfo {
        let id = &manifest.id;
        let kind = if self.builtins.contains(id) {
            ExtensionKind::Builtin
        } else {
            ExtensionKind::Recipe
        };
        let meta = self.store.read_meta(id);
        let missing_requires = self.missing_requires(id);
        ExtensionInfo {
            id: id.clone(),
            name: manifest.name.clone(),
            description: manifest.description.clone(),
            version: manifest.version.clone(),
            monogram: manifest.monogram.clone(),
            kind,
            enabled: state.enabled,
            selected: state.enabled && state.selected && missing_requires.is_empty(),
            source_url: meta.and_then(|meta| meta.source_url),
            update_url: self.recipe_update_url(id),
            missing_requires,
            update_available: self.update_available.get(id).cloned(),
            has_previous: kind == ExtensionKind::Recipe && self.store.has_previous(id),
        }
    }

    fn missing_requires(&self, id: &str) -> Vec<String> {
        self.runtime
            .dependencies(id)
            .map(|dependencies| {
                dependencies
                    .iter()
                    .filter(|dependency| !self.runtime.contains(dependency))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn recipe_update_url(&self, id: &str) -> Option<String> {
        if self.builtins.contains(id) {
            return None;
        }
        self.runtime.manifest(id)?;
        self.store
            .read_manifest(id)
            .ok()
            .and_then(|text| serde_json::from_str::<RecipeManifest>(&text).ok())
            .and_then(|recipe| recipe.update_url)
            .or_else(|| {
                self.store
                    .read_meta(id)
                    .and_then(|meta| meta.source_url)
                    .filter(|url| !url.is_empty())
            })
    }

    fn load_installed(&mut self) -> Result<(), ManagerError> {
        let ids = self
            .store
            .installed_ids()
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        for id in ids {
            if self.builtins.contains(&id) || self.runtime.contains(&id) {
                continue;
            }
            let Ok(text) = self.store.read_manifest(&id) else {
                continue;
            };
            let Ok(manifest) = load_manifest(&text, &self.app_version) else {
                continue;
            };
            if manifest.id != id {
                continue;
            }
            let _ = self.register_recipe(manifest);
        }
        Ok(())
    }

    fn seed_embedded(&mut self, embedded_recipes: &[&str]) -> Result<(), ManagerError> {
        let mut seeded = self.store.seeded();
        let seeded_set: BTreeSet<String> = seeded.iter().cloned().collect();
        let mut changed = false;
        for json in embedded_recipes {
            let Ok(manifest) = load_manifest(json, &self.app_version) else {
                continue;
            };
            if self.builtins.contains(&manifest.id) || seeded_set.contains(&manifest.id) {
                continue;
            }
            let id = manifest.id.clone();
            if !self.runtime.contains(&id) {
                let meta = InstallMeta {
                    source_url: None,
                    installed_at: now_seconds(),
                    content_hash: content_hash(json.as_bytes(), ""),
                };
                self.store
                    .write_manifest(&id, json.as_bytes())
                    .map_err(|error| ManagerError::Storage(error.to_string()))?;
                self.store
                    .write_meta(&id, &meta)
                    .map_err(|error| ManagerError::Storage(error.to_string()))?;
                self.register_recipe(manifest)?;
            }
            seeded.push(id);
            changed = true;
        }
        if changed {
            self.store
                .write_seeded(&seeded)
                .map_err(|error| ManagerError::Storage(error.to_string()))?;
        }
        Ok(())
    }

    fn register_recipe(&mut self, manifest: RecipeManifest) -> Result<(), ManagerError> {
        let documents = self.documents.for_recipe(&manifest);
        let extension = RecipeExtension::new(manifest, documents);
        self.runtime
            .register(&extension)
            .map_err(|error| ManagerError::InvalidManifest(error.to_string()))
    }

    fn replace_recipe(&mut self, manifest: RecipeManifest, raw: &[u8]) -> Result<(), ManagerError> {
        let id = manifest.id.clone();
        let old_raw = self.store.read_manifest(&id).ok();
        let old_manifest = old_raw
            .as_deref()
            .and_then(|text| load_manifest(text, &self.app_version).ok());
        self.store
            .write_manifest(&id, raw)
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        self.runtime.unregister(&id);
        if let Err(error) = self.register_recipe(manifest) {
            self.runtime.unregister(&id);
            if let Some(old) = old_manifest {
                let _ = self.register_recipe(old);
            }
            if let Some(bytes) = old_raw {
                let _ = self.store.write_manifest(&id, bytes.as_bytes());
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn set_state(
        &mut self,
        id: &str,
        enabled: bool,
        selected: bool,
    ) -> Result<ExtensionInfo, ManagerError> {
        if !self.runtime.contains(id) {
            return Err(ManagerError::NotFound(id.to_owned()));
        }
        if enabled && selected {
            let missing = self.missing_requires(id);
            if !missing.is_empty() {
                return Err(ManagerError::MissingRequires(missing.join(", ")));
            }
        }
        let state = ExtensionState {
            enabled,
            selected: enabled && selected,
        };
        self.runtime
            .config
            .extension_states
            .insert(id.to_owned(), state);
        self.save_config()?;
        self.info(id)
            .ok_or_else(|| ManagerError::NotFound(id.to_owned()))
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<ExtensionInfo, ManagerError> {
        self.set_state(id, enabled, enabled)
    }

    pub fn set_selected(
        &mut self,
        id: &str,
        selected: bool,
    ) -> Result<ExtensionInfo, ManagerError> {
        if !self.runtime.contains(id) {
            return Err(ManagerError::NotFound(id.to_owned()));
        }
        if selected {
            let missing = self.missing_requires(id);
            if !missing.is_empty() {
                return Err(ManagerError::MissingRequires(missing.join(", ")));
            }
        }
        let state = self
            .runtime
            .config
            .extension_states
            .get(id)
            .copied()
            .unwrap_or_default();
        self.set_state(id, state.enabled, selected)
    }

    fn save_config(&self) -> Result<(), ManagerError> {
        self.runtime
            .config
            .save(&self.runtime.paths.data.join("settings.json"))
            .map_err(|error| ManagerError::Storage(error.to_string()))
    }

    pub async fn add_extension(&mut self, url: &str) -> Result<ExtensionInfo, ManagerError> {
        validate_https_url(url)?;
        let text = self.fetcher.get_text(url).await.map_err(map_fetch_error)?;
        let manifest = load_manifest(&text, &self.app_version).map_err(map_manifest_error)?;
        if self.builtins.contains(&manifest.id) {
            return Err(ManagerError::Conflict(manifest.id));
        }
        if self.runtime.contains(&manifest.id) {
            return Err(ManagerError::Duplicate(manifest.id));
        }
        let meta = InstallMeta {
            source_url: Some(url.to_owned()),
            installed_at: now_seconds(),
            content_hash: content_hash(text.as_bytes(), url),
        };
        self.store
            .write_manifest(&manifest.id, text.as_bytes())
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        self.store
            .write_meta(&manifest.id, &meta)
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        let id = manifest.id.clone();
        if let Err(error) = self.register_recipe(manifest) {
            let _ = self.store.remove(&id);
            return Err(error);
        }
        if !self.missing_requires(&id).is_empty() {
            self.runtime.config.extension_states.insert(
                id.clone(),
                ExtensionState {
                    enabled: true,
                    selected: false,
                },
            );
            self.save_config()?;
        }
        self.info(&id).ok_or(ManagerError::NotFound(id))
    }

    pub fn remove_extension(&mut self, id: &str) -> Result<(), ManagerError> {
        if self.builtins.contains(id) {
            return Err(ManagerError::BuiltinImmutable(id.to_owned()));
        }
        if !self.runtime.contains(id) {
            return Err(ManagerError::NotFound(id.to_owned()));
        }
        self.store
            .remove(id)
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        let cache = self.runtime.paths.cache.join(id);
        let _ = std::fs::remove_dir_all(cache);
        self.runtime.unregister(id);
        self.runtime.config.extensions.remove(id);
        self.runtime.config.extension_states.remove(id);
        self.update_available.remove(id);
        self.save_config()?;
        Ok(())
    }

    /// Check update URLs for installed recipes; failures are skipped and not available.
    pub async fn check_updates(&mut self) -> Vec<AvailableUpdate> {
        let ids: Vec<String> = self
            .runtime
            .extensions()
            .filter(|(manifest, _)| !self.builtins.contains(&manifest.id))
            .map(|(manifest, _)| manifest.id.clone())
            .collect();
        let mut available = Vec::new();
        let mut found = BTreeMap::new();
        for id in ids {
            let Some(manifest) = self.runtime.manifest(&id).cloned() else {
                continue;
            };
            let Some(url) = self.recipe_update_url(&id) else {
                continue;
            };
            let Ok(text) = self.fetcher.get_text(&url).await else {
                continue;
            };
            let Ok(candidate) = load_manifest(&text, &self.app_version) else {
                continue;
            };
            if candidate.id != id || candidate.version <= manifest.version {
                continue;
            }
            found.insert(id.clone(), candidate.version.clone());
            available.push(AvailableUpdate {
                id,
                current: manifest.version,
                available: candidate.version,
            });
        }
        self.update_available = found;
        available
    }

    pub async fn update_extension(
        &mut self,
        id: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<ExtensionInfo, ManagerError> {
        if self.builtins.contains(id) {
            return Err(ManagerError::BuiltinImmutable(id.to_owned()));
        }
        let manifest = self
            .runtime
            .manifest(id)
            .cloned()
            .ok_or_else(|| ManagerError::NotFound(id.to_owned()))?;
        let url = self
            .recipe_update_url(id)
            .ok_or_else(|| ManagerError::NoUpdate(id.to_owned()))?;
        let text = self.fetcher.get_text(&url).await.map_err(map_fetch_error)?;
        let candidate = load_manifest(&text, &self.app_version).map_err(map_manifest_error)?;
        if candidate.id != id {
            return Err(ManagerError::InvalidManifest(format!(
                "update id {} does not match {id}",
                candidate.id
            )));
        }
        if candidate.version <= manifest.version {
            return Err(ManagerError::NoUpdate(id.to_owned()));
        }
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err(ManagerError::Cancelled(id.to_owned()));
        }
        let old_raw = self
            .store
            .read_manifest(id)
            .unwrap_or_else(|_| serde_json::to_string(&manifest).unwrap_or_default());
        self.store
            .write_previous(id, old_raw.as_bytes())
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        if let Err(error) = self.replace_recipe(candidate, text.as_bytes()) {
            let _ = self.store.remove_previous(id);
            return Err(error);
        }
        let meta = InstallMeta {
            source_url: self
                .store
                .read_meta(id)
                .and_then(|meta| meta.source_url)
                .or_else(|| Some(url.clone())),
            installed_at: self
                .store
                .read_meta(id)
                .map_or_else(now_seconds, |meta| meta.installed_at),
            content_hash: content_hash(text.as_bytes(), &url),
        };
        let _ = self.store.write_meta(id, &meta);
        self.update_available.remove(id);
        self.info(id)
            .ok_or_else(|| ManagerError::NotFound(id.to_owned()))
    }

    pub fn rollback_extension(&mut self, id: &str) -> Result<ExtensionInfo, ManagerError> {
        if self.builtins.contains(id) {
            return Err(ManagerError::BuiltinImmutable(id.to_owned()));
        }
        if !self.runtime.contains(id) {
            return Err(ManagerError::NotFound(id.to_owned()));
        }
        let previous = self
            .store
            .read_previous(id)
            .map_err(|_| ManagerError::NoRollback(id.to_owned()))?;
        let manifest = load_manifest(&previous, &self.app_version).map_err(map_manifest_error)?;
        if manifest.id != id {
            return Err(ManagerError::InvalidManifest(
                "previous manifest id mismatch".into(),
            ));
        }
        self.replace_recipe(manifest, previous.as_bytes())?;
        self.store
            .remove_previous(id)
            .map_err(|error| ManagerError::Storage(error.to_string()))?;
        self.update_available.remove(id);
        self.info(id)
            .ok_or_else(|| ManagerError::NotFound(id.to_owned()))
    }
}

fn validate_https_url(url: &str) -> Result<(), ManagerError> {
    let parsed = Url::parse(url).map_err(|error| ManagerError::InvalidUrl(error.to_string()))?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(ManagerError::InvalidUrl(url.to_owned()));
    }
    Ok(())
}

fn map_fetch_error(error: ExtError) -> ManagerError {
    match error {
        ExtError::InsecureUrl(url) => ManagerError::InvalidUrl(url),
        other => ManagerError::Network(other.to_string()),
    }
}

fn map_manifest_error(error: ManifestCompatibilityError) -> ManagerError {
    match error {
        ManifestCompatibilityError::Schema(_)
        | ManifestCompatibilityError::Api { .. }
        | ManifestCompatibilityError::App { .. } => ManagerError::Incompatible(error.to_string()),
        other => ManagerError::InvalidManifest(other.to_string()),
    }
}
