//! Composition of compiled extensions and their search providers.

use crate::{
    api::{ExtError, ExtResult, Extension, ExtensionContext, ExtensionManifest, Registry},
    config::{AppPaths, Config, ExtensionState},
    search::{self, Coverage, CoverageStatus, SearchResponse, SearchSource},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

fn merged_settings(
    defaults: &BTreeMap<String, serde_json::Value>,
    overrides: Option<&BTreeMap<String, serde_json::Value>>,
) -> BTreeMap<String, serde_json::Value> {
    let mut merged = defaults.clone();
    if let Some(overrides) = overrides {
        for (key, value) in overrides {
            match (merged.get_mut(key), value) {
                (Some(serde_json::Value::Object(base)), serde_json::Value::Object(over)) => {
                    merge_object(base, over);
                }
                _ => {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
    }
    merged
}

fn merge_object(
    base: &mut serde_json::Map<String, serde_json::Value>,
    overrides: &serde_json::Map<String, serde_json::Value>,
) {
    for (key, value) in overrides {
        match (base.get_mut(key), value) {
            (Some(serde_json::Value::Object(nested)), serde_json::Value::Object(over)) => {
                merge_object(nested, over);
            }
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

struct Entry {
    manifest: ExtensionManifest,
    registry: Registry,
    dependencies: Vec<String>,
}

pub struct Runtime {
    entries: BTreeMap<String, Entry>,
    pub config: Config,
    pub paths: AppPaths,
}

impl Runtime {
    pub fn new(config: Config, paths: AppPaths) -> Self {
        Self {
            entries: BTreeMap::new(),
            config,
            paths,
        }
    }

    pub fn register(&mut self, extension: &dyn Extension) -> ExtResult<()> {
        let manifest = extension.manifest().clone();
        if !crate::api::valid_id(&manifest.id) {
            return Err(ExtError::InvalidManifest(manifest.id));
        }
        if self.entries.contains_key(&manifest.id) {
            return Err(ExtError::Duplicate(manifest.id));
        }
        let mut registry = Registry::default();
        extension.register(&mut registry)?;
        self.entries.insert(
            manifest.id.clone(),
            Entry {
                manifest,
                registry,
                dependencies: extension.dependencies().to_vec(),
            },
        );
        Ok(())
    }

    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    pub fn manifest(&self, id: &str) -> Option<&ExtensionManifest> {
        self.entries.get(id).map(|entry| &entry.manifest)
    }

    pub fn dependencies(&self, id: &str) -> Option<&[String]> {
        self.entries
            .get(id)
            .map(|entry| entry.dependencies.as_slice())
    }

    pub fn unregister(&mut self, id: &str) -> bool {
        self.entries.remove(id).is_some()
    }

    pub fn extensions(&self) -> impl Iterator<Item = (&ExtensionManifest, ExtensionState)> {
        self.entries.values().map(|entry| {
            let state = self
                .config
                .extension_states
                .get(&entry.manifest.id)
                .copied()
                .unwrap_or_default();
            (&entry.manifest, state)
        })
    }

    pub fn resolve_source(
        &self,
        result: &crate::api::SearchResult,
    ) -> ExtResult<(
        std::sync::Arc<dyn crate::api::SearchProvider>,
        ExtensionContext,
    )> {
        let (extension_id, provider_id) = result
            .source
            .split_once('/')
            .ok_or_else(|| ExtError::Extension("Unknown search source".into()))?;
        let entry = self
            .entries
            .get(extension_id)
            .ok_or_else(|| ExtError::Extension("Unknown extension".into()))?;
        let provider = entry
            .registry
            .search(provider_id)
            .ok_or_else(|| ExtError::Extension("Unknown provider".into()))?
            .clone();
        let settings = merged_settings(
            &entry.manifest.settings,
            self.config.extensions.get(extension_id),
        );
        let context = ExtensionContext {
            settings,
            data_dir: self.paths.data.join(extension_id),
            cache_dir: self.paths.cache.join(extension_id),
        };
        Ok((provider, context))
    }

    pub fn search_sources(&self) -> Vec<SearchSource> {
        self.search_plan().0
    }

    /// Build one search plan for selected extensions, expanding aggregates
    /// without querying the same dependency twice.
    pub fn search_plan(&self) -> (Vec<SearchSource>, Vec<Coverage>) {
        let mut sources = Vec::new();
        let mut errors = Vec::new();
        let mut visited = BTreeSet::new();
        let mut visiting = BTreeSet::new();
        for (manifest, state) in self.extensions() {
            if !state.enabled || !state.selected {
                continue;
            }
            self.collect_dependencies(
                &manifest.id,
                &mut visiting,
                &mut visited,
                &mut sources,
                &mut errors,
            );
        }
        (sources, errors)
    }

    fn append_sources(&self, entry: &Entry, sources: &mut Vec<SearchSource>) {
        let manifest = &entry.manifest;
        let settings =
            merged_settings(&manifest.settings, self.config.extensions.get(&manifest.id));
        for (id, provider) in entry.registry.searches() {
            let capabilities = provider.capabilities();
            if capabilities.supports && !capabilities.aggregate {
                sources.push(SearchSource {
                    id: format!("{}/{}", manifest.id, id),
                    provider: provider.clone(),
                    context: ExtensionContext {
                        settings: settings.clone(),
                        data_dir: self.paths.data.join(&manifest.id),
                        cache_dir: self.paths.cache.join(&manifest.id),
                    },
                });
            }
        }
    }

    /// Search an extension and its dependencies. Dependencies need to be enabled,
    /// but need not be selected separately for global search.
    pub async fn search_extension(
        &self,
        id: &str,
        query: &str,
        year: Option<u16>,
    ) -> SearchResponse {
        let mut sources = Vec::new();
        let mut errors = Vec::new();
        self.collect_dependencies(
            id,
            &mut BTreeSet::new(),
            &mut BTreeSet::new(),
            &mut sources,
            &mut errors,
        );
        let mut response = search::search(
            sources,
            query,
            year,
            self.config.search_limit,
            Duration::from_secs(15),
        )
        .await;
        response.coverage.extend(errors);
        response.coverage.sort_by(|a, b| a.source.cmp(&b.source));
        response
    }

    fn collect_dependencies(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
        sources: &mut Vec<SearchSource>,
        errors: &mut Vec<Coverage>,
    ) {
        if visiting.contains(id) {
            errors.push(Coverage {
                source: id.into(),
                status: CoverageStatus::Error("Circular dependency".into()),
            });
            return;
        }
        if !visited.insert(id.into()) {
            return;
        }
        let Some(entry) = self.entries.get(id) else {
            errors.push(Coverage {
                source: id.into(),
                status: CoverageStatus::Error("Missing extension".into()),
            });
            return;
        };
        if !self
            .config
            .extension_states
            .get(id)
            .copied()
            .unwrap_or_default()
            .enabled
        {
            errors.push(Coverage {
                source: id.into(),
                status: CoverageStatus::Error("Extension disabled".into()),
            });
            return;
        }
        visiting.insert(id.into());
        self.append_sources(entry, sources);
        for dependency in &entry.dependencies {
            self.collect_dependencies(dependency, visiting, visited, sources, errors);
        }
        visiting.remove(id);
    }

    pub async fn search(&self, query: &str, year: Option<u16>) -> SearchResponse {
        let (sources, errors) = self.search_plan();
        let mut response = search::search(
            sources,
            query,
            year,
            self.config.search_limit,
            Duration::from_secs(15),
        )
        .await;
        response.coverage.extend(errors);
        response.coverage.sort_by(|a, b| a.source.cmp(&b.source));
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{SearchCapabilities, SearchProvider, SearchResult, YearMode};
    use async_trait::async_trait;
    use std::sync::Arc;

    struct Fixture {
        manifest: ExtensionManifest,
    }

    struct Provider;

    impl Extension for Fixture {
        fn manifest(&self) -> &ExtensionManifest {
            &self.manifest
        }

        fn register(&self, registry: &mut Registry) -> ExtResult<()> {
            registry.register_search("fixture", Arc::new(Provider))
        }
    }

    #[async_trait]
    impl SearchProvider for Provider {
        fn capabilities(&self) -> SearchCapabilities {
            SearchCapabilities {
                supports: true,
                year_mode: YearMode::None,
                aggregate: false,
            }
        }

        async fn search(
            &self,
            _: &ExtensionContext,
            query: &str,
            _: Option<u16>,
        ) -> ExtResult<Vec<SearchResult>> {
            Ok(vec![SearchResult {
                title: query.into(),
                url: "https://example.invalid/item".into(),
                source: "fixture".into(),
                referer: None,
                year: None,
                kind: None,
                score: 1.0,
            }])
        }
    }

    #[tokio::test]
    async fn registered_extension_participates_when_selected()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = Fixture {
            manifest: ExtensionManifest {
                id: "fixture".into(),
                name: "Fixture".into(),
                version: semver::Version::parse("1.0.0")?,
                api: semver::VersionReq::parse("^1.0")?,
                description: "Test fixture".into(),
                monogram: None,
                settings: Default::default(),
            },
        };
        let mut runtime = Runtime::new(
            Config::default(),
            AppPaths {
                data: Default::default(),
                cache: Default::default(),
                downloads: Default::default(),
            },
        );
        runtime.register(&fixture)?;
        assert!(runtime.register(&fixture).is_err());
        assert_eq!(runtime.search("Example", None).await.results.len(), 1);
        runtime.config.extension_states.insert(
            "fixture".into(),
            ExtensionState {
                enabled: true,
                selected: false,
            },
        );
        assert!(runtime.search("Example", None).await.results.is_empty());
        Ok(())
    }
}
