use async_trait::async_trait;
use openstream_api::{
    FlowOutcome, Registry, SearchCapabilities, SearchProvider, YearMode,
    recipe::{RecipeManifest, RecipeStep},
    valid_id,
};
use std::sync::Arc;

struct Fixture;
#[async_trait]
impl SearchProvider for Fixture {
    fn capabilities(&self) -> SearchCapabilities {
        SearchCapabilities {
            supports: true,
            year_mode: YearMode::None,
            aggregate: false,
        }
    }

    async fn search(
        &self,
        _: &openstream_api::ExtensionContext,
        _: &str,
        _: Option<u16>,
    ) -> openstream_api::ExtResult<Vec<openstream_api::SearchResult>> {
        Ok(Vec::new())
    }
}

#[test]
fn registry_rejects_duplicate_ids() {
    let mut registry = Registry::default();
    assert!(
        registry
            .register_search("fixture", Arc::new(Fixture))
            .is_ok()
    );
    assert!(registry.search("fixture").is_some());
    assert!(
        registry
            .register_search("fixture", Arc::new(Fixture))
            .is_err()
    );
    assert!(
        registry
            .register_search("Invalid", Arc::new(Fixture))
            .is_err()
    );
}

#[test]
fn ids_follow_contract() {
    for id in ["a", "0", "a_1-b"] {
        assert!(valid_id(id));
    }
    for id in ["", "_a", "A", "a b", "é"] {
        assert!(!valid_id(id));
    }
}

#[test]
fn recipe_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let json = r#"{
      "schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
      "id":"fixture","name":"Fixture","version":"1.0.0","description":"Test",
      "permissions":{"hosts":["example.invalid"]},
      "search":[{"op":"url","template":"{query}","output":"url"},
                {"op":"fetch","input":"url","format":"html","output":"page"}]
    }"#;
    let recipe: RecipeManifest = serde_json::from_str(json)?;
    assert!(matches!(recipe.search[0], RecipeStep::Url { .. }));
    let encoded = serde_json::to_string(&recipe)?;
    assert_eq!(recipe, serde_json::from_str(&encoded)?);
    assert!(serde_json::from_str::<RecipeStep>(r#"{"op":"unknown"}"#).is_err());
    Ok(())
}

#[test]
fn cancelled_flow_serializes() -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string(&FlowOutcome::Cancelled)?;
    assert_eq!(
        serde_json::from_str::<FlowOutcome>(&json)?,
        FlowOutcome::Cancelled
    );
    Ok(())
}
