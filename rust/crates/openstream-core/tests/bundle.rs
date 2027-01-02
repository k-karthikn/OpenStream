use async_trait::async_trait;
use openstream_core::{
    api::{ExtError, ExtResult},
    bundle::register_bundle,
    config::{AppPaths, Config},
    recipe::Documents,
    runtime::Runtime,
};
use semver::Version;
use std::sync::Arc;

struct OfflineDocuments;

#[async_trait]
impl Documents for OfflineDocuments {
    async fn fetch(&self, _: &str) -> ExtResult<String> {
        Err(ExtError::Http("No fixture document".into()))
    }
}

#[test]
fn embedded_recipes_are_registered_for_search() -> Result<(), Box<dyn std::error::Error>> {
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    register_bundle(
        &mut runtime,
        &[],
        &[include_str!("fixtures/recipe.json")],
        &Version::new(0, 1, 0),
        Arc::new(OfflineDocuments),
    )?;
    assert_eq!(runtime.extensions().count(), 1);
    assert_eq!(runtime.search_sources().len(), 1);
    Ok(())
}

#[test]
fn incompatible_bundle_reports_an_error() {
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    let result = register_bundle(
        &mut runtime,
        &[],
        &[include_str!("fixtures/recipe.json")],
        &Version::new(0, 0, 1),
        Arc::new(OfflineDocuments),
    );
    assert!(matches!(result, Err(ExtError::InvalidRecipe(_))));
    assert_eq!(runtime.extensions().count(), 0);
}
