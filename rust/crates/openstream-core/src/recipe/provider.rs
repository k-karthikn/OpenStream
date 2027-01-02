//! Adapts a recipe and its document source to the extension contract.

use super::{Documents, execute};
use crate::api::{
    ExtError, ExtResult, Extension, ExtensionContext, ExtensionManifest, FlowOutcome, MediaRequest,
    Registry, SearchCapabilities, SearchProvider, SearchResult, YearMode, recipe::RecipeManifest,
};
use async_trait::async_trait;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub struct RecipeExtension {
    manifest: ExtensionManifest,
    recipe: RecipeManifest,
    documents: Arc<dyn Documents>,
}

impl RecipeExtension {
    pub fn new(recipe: RecipeManifest, documents: Arc<dyn Documents>) -> Self {
        let manifest = ExtensionManifest {
            id: recipe.id.clone(),
            name: recipe.name.clone(),
            version: recipe.version.clone(),
            api: recipe.api_version.clone(),
            description: recipe.description.clone(),
            monogram: recipe.monogram.clone(),
            settings: recipe
                .settings
                .iter()
                .map(|(key, setting)| {
                    let value = match setting {
                        crate::api::recipe::Setting::String { default }
                        | crate::api::recipe::Setting::Enum { default, .. } => json!(default),
                        crate::api::recipe::Setting::Boolean { default } => json!(default),
                        crate::api::recipe::Setting::Number { default, .. } => json!(default),
                        crate::api::recipe::Setting::Strings { default } => json!(default),
                        crate::api::recipe::Setting::Object { default } => json!(default),
                    };
                    (key.clone(), value)
                })
                .collect(),
        };
        Self {
            manifest,
            recipe,
            documents,
        }
    }
}

impl Extension for RecipeExtension {
    fn dependencies(&self) -> &[String] {
        &self.recipe.requires
    }

    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn register(&self, registry: &mut Registry) -> ExtResult<()> {
        registry.register_search(
            &self.manifest.id,
            Arc::new(Self {
                manifest: self.manifest.clone(),
                recipe: self.recipe.clone(),
                documents: self.documents.clone(),
            }),
        )
    }
}

#[async_trait]
impl SearchProvider for RecipeExtension {
    fn capabilities(&self) -> SearchCapabilities {
        let capabilities = &self.recipe.capabilities;
        SearchCapabilities {
            supports: capabilities
                .supports
                .unwrap_or(!self.recipe.search.is_empty()),
            year_mode: capabilities.year_mode.unwrap_or(YearMode::None),
            aggregate: capabilities
                .aggregate
                .unwrap_or(!self.recipe.requires.is_empty()),
        }
    }

    async fn search(
        &self,
        context: &ExtensionContext,
        query: &str,
        year: Option<u16>,
    ) -> ExtResult<Vec<SearchResult>> {
        let mut values = context.settings.clone();
        values.insert("query".into(), json!(query));
        values.insert("year".into(), json!(year));
        values.insert("source".into(), json!(self.manifest.id));
        Ok(
            execute(&self.recipe.search, values, self.documents.as_ref())
                .await?
                .results,
        )
    }

    async fn resolve(
        &self,
        context: &ExtensionContext,
        result: &SearchResult,
    ) -> ExtResult<Option<MediaRequest>> {
        let mut values: BTreeMap<String, Value> = context.settings.clone();
        values.insert("title".into(), json!(result.title));
        values.insert("url".into(), json!(result.url));
        values.insert("source".into(), json!(result.source));
        let outcome = execute(&self.recipe.resolve, values, self.documents.as_ref()).await?;
        match outcome.flow {
            Some(FlowOutcome::Ready { request }) => Ok(Some(request)),
            None | Some(FlowOutcome::Cancelled) => Ok(None),
            Some(FlowOutcome::Choice { .. }) => Err(ExtError::Extension(
                "This resolve flow requires a choice".into(),
            )),
        }
    }
    async fn resolve_flow(
        &self,
        context: &ExtensionContext,
        result: &SearchResult,
    ) -> ExtResult<Option<FlowOutcome>> {
        let mut values = context.settings.clone();
        values.insert("title".into(), json!(result.title));
        values.insert("url".into(), json!(result.url));
        values.insert("source".into(), json!(result.source));
        Ok(
            execute(&self.recipe.resolve, values, self.documents.as_ref())
                .await?
                .flow,
        )
    }

    async fn resume_flow(
        &self,
        _: &ExtensionContext,
        continuation: Value,
        choice_id: &str,
    ) -> ExtResult<FlowOutcome> {
        super::resume(continuation, choice_id, self.documents.as_ref()).await
    }
}
