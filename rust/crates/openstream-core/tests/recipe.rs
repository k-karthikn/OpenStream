use async_trait::async_trait;
use openstream_core::{
    api::{ExtError, ExtResult, FlowOutcome, recipe::RecipeManifest},
    recipe::{Documents, execute},
};
use serde_json::json;
use std::collections::BTreeMap;

struct Fixture;

#[async_trait]
impl Documents for Fixture {
    async fn fetch(&self, url: &str) -> ExtResult<String> {
        match url {
            "https://example.invalid/catalogue" => {
                Ok("<a href='https://example.invalid/item'>Example</a>".into())
            }
            _ => Err(ExtError::Http("Missing fixture".into())),
        }
    }
}

#[tokio::test]
async fn search_and_resolve_fixture() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: RecipeManifest = serde_json::from_str(include_str!("fixtures/recipe.json"))?;
    let output = execute(&manifest.search, BTreeMap::new(), &Fixture).await?;
    assert_eq!(output.results.len(), 1);
    let result = &output.results[0];
    assert_eq!(result.title, "Example");
    let values = BTreeMap::from([
        ("title".into(), json!(result.title)),
        ("url".into(), json!(result.url)),
    ]);
    let resolved = execute(&manifest.resolve, values, &Fixture).await?;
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

#[tokio::test]
async fn choice_resumes_with_selected_entry() -> Result<(), Box<dyn std::error::Error>> {
    use openstream_core::api::recipe::RecipeStep;
    use openstream_core::recipe::resume;
    let steps: Vec<RecipeStep> = serde_json::from_value(json!([
        {"op":"choices", "input":"releases", "label":"title"},
        {"op":"emit_media", "input":"releases", "kind":"stream"}
    ]))?;
    let values = BTreeMap::from([(
        "releases".into(),
        json!([
            {"title":"First", "url":"https://example.invalid/first"},
            {"title":"Second", "url":"https://example.invalid/second"}
        ]),
    )]);
    let flow = execute(&steps, values, &Fixture)
        .await?
        .flow
        .ok_or("missing flow")?;
    let FlowOutcome::Choice {
        prompt,
        continuation,
    } = flow
    else {
        return Err("expected choice".into());
    };
    assert_eq!(prompt.options.len(), 2);
    let FlowOutcome::Ready { request } = resume(continuation.clone(), "1", &Fixture).await? else {
        return Err("expected media".into());
    };
    assert_eq!(request.title, "Second");
    assert!(resume(continuation, "9", &Fixture).await.is_err());
    Ok(())
}
