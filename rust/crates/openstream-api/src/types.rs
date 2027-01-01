use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub title: String,
    pub url: String,
    pub referer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub source: String,
    pub referer: Option<String>,
    pub year: Option<u16>,
    pub kind: Option<MediaKind>,
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub url: String,
    pub body: String,
    pub media_type: Option<String>,
    pub disposition: Option<String>,
    pub is_media: bool,
    pub is_hls: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Media,
    Stream,
    Magnet,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaRequest {
    pub url: String,
    pub title: String,
    pub referer: Option<String>,
    pub kind: MediaKind,
    #[serde(default)]
    pub fallbacks: Vec<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub filename: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RequestOptions {
    pub referer: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YearMode {
    None,
    Text,
    Catalogue,
    Filter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchCapabilities {
    pub supports: bool,
    pub year_mode: YearMode,
    pub aggregate: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoicePrompt {
    pub title: String,
    pub options: Vec<ChoiceOption>,
}

/// Continuation data is owned by the handler and round-tripped by the caller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FlowOutcome {
    Ready {
        request: MediaRequest,
    },
    Choice {
        prompt: ChoicePrompt,
        continuation: serde_json::Value,
    },
    Cancelled,
}
