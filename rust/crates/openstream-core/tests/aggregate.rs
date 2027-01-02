use async_trait::async_trait;
use openstream_core::{
    api::{
        ExtError, ExtResult, Extension, ExtensionContext, ExtensionManifest, Registry,
        SearchCapabilities, SearchProvider, SearchResult, YearMode, recipe::RecipeManifest,
    },
    config::{AppPaths, Config},
    recipe::{Documents, RecipeExtension},
    runtime::Runtime,
    search::CoverageStatus,
};
use semver::{Version, VersionReq};
use std::sync::Arc;

struct FixtureDocuments;
#[async_trait]
impl Documents for FixtureDocuments {
    async fn fetch(&self, _: &str) -> ExtResult<String> {
        Err(ExtError::Http("No documents".into()))
    }
}

struct Fixture {
    manifest: ExtensionManifest,
    fail: bool,
}

impl Extension for Fixture {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }
    fn register(&self, registry: &mut Registry) -> ExtResult<()> {
        registry.register_search(
            "search",
            Arc::new(Provider {
                id: self.manifest.id.clone(),
                fail: self.fail,
            }),
        )
    }
}

struct Provider {
    id: String,
    fail: bool,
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
        if self.fail {
            return Err(ExtError::NoResults);
        }
        Ok(vec![SearchResult {
            title: query.into(),
            url: format!("https://example.invalid/{}", self.id),
            source: self.id.clone(),
            referer: None,
            year: None,
            kind: None,
            score: 1.0,
        }])
    }
}

fn fixture(id: &str, fail: bool) -> Fixture {
    Fixture {
        manifest: ExtensionManifest {
            id: id.into(),
            name: id.into(),
            version: Version::new(1, 0, 0),
            api: VersionReq::STAR,
            description: String::new(),
            monogram: None,
            settings: Default::default(),
        },
        fail,
    }
}

fn aggregate(id: &str, requires: &[&str]) -> Result<RecipeExtension, serde_json::Error> {
    let manifest: RecipeManifest = serde_json::from_value(serde_json::json!({
        "schemaVersion": 1, "apiVersion": "^1.0", "minAppVersion": "0.1.0",
        "id": id, "name": id, "version": "1.0.0", "description": "Fixture",
        "permissions": { "hosts": [] }, "requires": requires
    }))?;
    Ok(RecipeExtension::new(manifest, Arc::new(FixtureDocuments)))
}

#[tokio::test]
async fn aggregate_merges_dependencies_and_reports_failures()
-> Result<(), Box<dyn std::error::Error>> {
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    runtime.register(&fixture("good", false))?;
    runtime.register(&fixture("failed", true))?;
    runtime.register(&aggregate("group", &["good", "failed", "missing"])?)?;
    let response = runtime.search_extension("group", "Example", None).await;
    assert_eq!(response.results.len(), 1);
    assert_eq!(response.results[0].source, "good/search");
    assert_eq!(response.coverage.len(), 3);
    assert!(
        response
            .coverage
            .iter()
            .any(|c| c.source == "missing" && matches!(c.status, CoverageStatus::Error(_)))
    );
    assert!(
        response
            .coverage
            .iter()
            .any(|c| c.source == "failed/search" && matches!(c.status, CoverageStatus::Error(_)))
    );
    Ok(())
}

#[tokio::test]
async fn nested_aggregates_deduplicate_and_report_cycles() -> Result<(), Box<dyn std::error::Error>>
{
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    runtime.register(&fixture("good", false))?;
    runtime.register(&aggregate("outer", &["inner", "good"])?)?;
    runtime.register(&aggregate("inner", &["outer", "good"])?)?;
    let response = runtime.search_extension("outer", "Example", None).await;
    assert_eq!(response.results.len(), 1);
    assert_eq!(response.coverage.len(), 2);
    assert!(
        response
            .coverage
            .iter()
            .any(|c| c.source == "outer" && matches!(c.status, CoverageStatus::Error(_)))
    );
    Ok(())
}

#[tokio::test]
async fn selected_aggregate_includes_unselected_dependencies_once()
-> Result<(), Box<dyn std::error::Error>> {
    use openstream_core::config::ExtensionState;
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    runtime.register(&fixture("good", false))?;
    runtime.register(&aggregate("group", &["good"])?)?;
    runtime.config.extension_states.insert(
        "good".into(),
        ExtensionState {
            enabled: true,
            selected: false,
        },
    );
    let response = runtime.search("Example", None).await;
    assert_eq!(response.results.len(), 1);
    runtime.config.extension_states.clear();
    let response = runtime.search("Example", None).await;
    assert_eq!(response.coverage.len(), 1);
    runtime.config.extension_states.insert(
        "good".into(),
        ExtensionState {
            enabled: false,
            selected: false,
        },
    );
    let response = runtime.search("Example", None).await;
    assert!(response.results.is_empty());
    assert!(matches!(
        response.coverage[0].status,
        CoverageStatus::Error(_)
    ));
    Ok(())
}
