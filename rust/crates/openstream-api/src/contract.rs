use crate::{FlowOutcome, MediaRequest, SearchCapabilities, SearchResult};
use async_trait::async_trait;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExtError {
    #[error("scrape failed: {0}")]
    Scrape(String),
    #[error("no results")]
    NoResults,
    #[error("extension failed: {0}")]
    Extension(String),
    #[error("incompatible API version: {0}")]
    ApiMismatch(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("HTTP request failed: {0}")]
    Http(String),
    #[error("insecure URL (HTTPS required): {0}")]
    InsecureUrl(String),
    #[error("host is not allowed by recipe permissions: {0}")]
    BlockedHost(String),
    #[error("response exceeds size limit of {0} bytes")]
    ResponseTooLarge(usize),
    #[error("too many redirects (limit {0})")]
    TooManyRedirects(u8),
    #[error("invalid recipe: {0}")]
    InvalidRecipe(String),
    #[error("invalid extension manifest: {0}")]
    InvalidManifest(String),
    #[error("duplicate registration: {0}")]
    Duplicate(String),
}

pub type ExtResult<T> = Result<T, ExtError>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub id: String,
    pub name: String,
    pub version: Version,
    pub api: VersionReq,
    pub description: String,
    #[serde(default)]
    pub monogram: Option<String>,
    #[serde(default)]
    pub settings: BTreeMap<String, Value>,
}

/// Identifiers start with a lowercase ASCII letter or digit.
pub fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    bytes
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// Per-extension runtime values. Services can be added as the core develops.
#[derive(Debug, Clone)]
pub struct ExtensionContext {
    pub settings: BTreeMap<String, Value>,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl ExtensionContext {
    pub fn setting(&self, key: &str) -> Option<&Value> {
        self.settings.get(key)
    }
}

#[async_trait]
pub trait SearchProvider: Send + Sync {
    fn capabilities(&self) -> SearchCapabilities;

    async fn search(
        &self,
        context: &ExtensionContext,
        query: &str,
        year: Option<u16>,
    ) -> ExtResult<Vec<SearchResult>>;

    async fn resolve(
        &self,
        _context: &ExtensionContext,
        _result: &SearchResult,
    ) -> ExtResult<Option<MediaRequest>> {
        Ok(None)
    }
    async fn resolve_flow(
        &self,
        context: &ExtensionContext,
        result: &SearchResult,
    ) -> ExtResult<Option<FlowOutcome>> {
        Ok(self
            .resolve(context, result)
            .await?
            .map(|request| FlowOutcome::Ready { request }))
    }

    async fn resume_flow(
        &self,
        _context: &ExtensionContext,
        _continuation: Value,
        _choice_id: &str,
    ) -> ExtResult<FlowOutcome> {
        Err(ExtError::Extension(
            "This provider has no continuation".into(),
        ))
    }
}

#[async_trait]
pub trait CommandHandler: Send + Sync {
    async fn start(&self, context: &ExtensionContext, input: Value) -> ExtResult<FlowOutcome>;

    async fn resume(
        &self,
        context: &ExtensionContext,
        continuation: Value,
        choice_id: &str,
    ) -> ExtResult<FlowOutcome>;
}

pub trait Extension: Send + Sync {
    fn manifest(&self) -> &ExtensionManifest;
    fn register(&self, registry: &mut Registry) -> ExtResult<()>;
    /// Extensions whose search results are combined by this extension.
    fn dependencies(&self) -> &[String] {
        &[]
    }
}

/// Search and command identifiers occupy separate namespaces.
#[derive(Default)]
pub struct Registry {
    searches: BTreeMap<String, Arc<dyn SearchProvider>>,
    commands: BTreeMap<String, Arc<dyn CommandHandler>>,
}

impl Registry {
    pub fn register_search(
        &mut self,
        id: &str,
        provider: Arc<dyn SearchProvider>,
    ) -> ExtResult<()> {
        validate_registration(id, self.searches.contains_key(id))?;
        self.searches.insert(id.to_owned(), provider);
        Ok(())
    }

    pub fn register_command(
        &mut self,
        id: &str,
        handler: Arc<dyn CommandHandler>,
    ) -> ExtResult<()> {
        validate_registration(id, self.commands.contains_key(id))?;
        self.commands.insert(id.to_owned(), handler);
        Ok(())
    }

    pub fn search(&self, id: &str) -> Option<&Arc<dyn SearchProvider>> {
        self.searches.get(id)
    }

    pub fn searches(&self) -> impl Iterator<Item = (&str, &Arc<dyn SearchProvider>)> {
        self.searches
            .iter()
            .map(|(id, provider)| (id.as_str(), provider))
    }

    pub fn command(&self, id: &str) -> Option<&Arc<dyn CommandHandler>> {
        self.commands.get(id)
    }
}

fn validate_registration(id: &str, exists: bool) -> ExtResult<()> {
    if !valid_id(id) {
        return Err(ExtError::InvalidManifest(format!("invalid id: {id}")));
    }
    if exists {
        return Err(ExtError::Duplicate(id.to_owned()));
    }
    Ok(())
}
