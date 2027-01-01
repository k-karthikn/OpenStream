use openstream_core::{
    api::{ExtError, ExtResult, FlowOutcome, recipe::RecipeManifest},
    recipe::{Documents, execute},
};
use serde_json::json;
use std::collections::BTreeMap;

struct Fixture;

impl Documents for Fixture {
    fn fetch(&self, url: &str) -> ExtResult<String> {
        match url {
            "https://example.invalid/catalogue" => {
                Ok("<a href='https://example.invalid/item'>Example</a>".into())
            }
            _ => Err(ExtError::Http("Missing fixture".into())),
        }
    }
}

#[test]
fn search_and_resolve_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: RecipeManifest = serde_json::from_str(include_str!("fixtures/recipe.json"))?;
    let output = execute(&manifest.search, BTreeMap::new(), &Fixture)?;
    assert_eq!(output.results.len(), 1);
    let result = &output.results[0];
    assert_eq!(result.title, "Example");
    let values = BTreeMap::from([
        ("title".into(), json!(result.title)),
        ("url".into(), json!(result.url)),
    ]);
    let resolved = execute(&manifest.resolve, values, &Fixture)?;
    assert!(matches!(resolved.flow, Some(FlowOutcome::Ready { .. })));
    Ok(())
}

#[tokio::test]
async fn recipe_participates_in_global_search() -> Result<(), Box<dyn std::error::Error>> {
    use openstream_core::{
        config::{AppPaths, Config},
        recipe::RecipeExtension,
        runtime::Runtime,
    };
    use std::sync::Arc;

    let manifest: RecipeManifest = serde_json::from_str(include_str!("fixtures/recipe.json"))?;
    let extension = RecipeExtension::new(manifest, Arc::new(Fixture));
    let mut runtime = Runtime::new(
        Config::default(),
        AppPaths {
            data: Default::default(),
            cache: Default::default(),
            downloads: Default::default(),
        },
    );
    runtime.register(&extension)?;
    let response = runtime.search("Example", None).await;
    assert_eq!(response.results.len(), 1);
    let item = &response.results[0];
    let (provider, context) = runtime.resolve_source(item)?;
    let media = provider
        .resolve(&context, item)
        .await?
        .ok_or("missing media")?;
    assert_eq!(media.url, "https://example.invalid/item");
    Ok(())
}
