//! Serializable recipe vocabulary. Execution is provided by the core runtime.

use crate::MediaKind;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const RECIPE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecipeManifest {
    pub schema_version: u32,
    pub api_version: VersionReq,
    pub min_app_version: Version,
    pub id: String,
    pub name: String,
    pub version: Version,
    pub description: String,
    pub icon: Option<String>,
    pub update_url: Option<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    pub permissions: RecipePermissions,
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
    #[serde(default)]
    pub search: Vec<RecipeStep>,
    #[serde(default)]
    pub resolve: Vec<RecipeStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipePermissions {
    pub hosts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Setting {
    String {
        default: String,
    },
    Boolean {
        default: bool,
    },
    Number {
        default: f64,
        min: Option<f64>,
        max: Option<f64>,
    },
    Strings {
        default: Vec<String>,
    },
    Enum {
        default: String,
        options: Vec<String>,
    },
}

/// Steps refer to named values produced by earlier steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecipeStep {
    Record {
        fields: BTreeMap<String, String>,
        output: String,
    },
    ParseJson {
        input: String,
        output: String,
    },
    Url {
        template: String,
        output: String,
    },
    Validate {
        input: String,
        rule: InputRule,
    },
    Fetch {
        input: String,
        format: FetchFormat,
        output: String,
    },
    Crawl {
        input: String,
        entry_selector: String,
        link_selector: String,
        next_selector: Option<String>,
        max_pages: u32,
        max_items: u32,
        output: String,
    },
    Select {
        input: String,
        selector: String,
        attribute: Option<String>,
        output: String,
    },
    Capture {
        input: String,
        pattern: String,
        output: String,
    },
    JsonPath {
        input: String,
        path: String,
        output: String,
    },
    Filter {
        input: String,
        predicate: String,
        value: Value,
        output: String,
    },
    Sort {
        input: String,
        key: String,
        descending: bool,
        output: String,
    },
    Group {
        input: String,
        key: String,
        output: String,
    },
    Dedupe {
        input: String,
        key: String,
        output: String,
    },
    Limit {
        input: String,
        count: u32,
        output: String,
    },
    Format {
        template: String,
        output: String,
    },
    EmitResults {
        input: String,
    },
    Choices {
        input: String,
        label: String,
    },
    EmitMedia {
        input: String,
        kind: MediaKind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputRule {
    NonEmpty,
    FourDigitYear,
    AlphabeticFirstLetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchFormat {
    Html,
    Json,
}
