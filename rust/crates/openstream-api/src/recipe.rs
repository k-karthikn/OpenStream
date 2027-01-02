//! Serializable recipe vocabulary. Execution is provided by the core runtime.

use crate::{MediaKind, YearMode};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const RECIPE_SCHEMA_VERSION: u32 = 1;

/// Hard safety limits enforced by the core validator and engine.
pub const MAX_MANIFEST_BYTES: usize = 256 * 1024;
pub const MAX_STEPS_PER_PHASE: usize = 64;
pub const MAX_CRAWL_PAGES: u32 = 20;
pub const MAX_ITEMS: u32 = 200;
pub const MAX_REGEX_LENGTH: usize = 256;
pub const MAX_SELECTOR_LENGTH: usize = 512;
pub const MAX_TEMPLATE_LENGTH: usize = 2048;
pub const MAX_HOSTS: usize = 32;
pub const MAX_SETTINGS: usize = 32;
pub const MAX_REQUIRES: usize = 16;
pub const MAX_RECORD_FIELDS: usize = 32;
pub const MAX_NAME_LENGTH: usize = 100;
pub const MAX_DESCRIPTION_LENGTH: usize = 2000;
pub const MAX_ICON_LENGTH: usize = 512;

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
    #[serde(default)]
    pub monogram: Option<String>,
    pub update_url: Option<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub capabilities: RecipeCapabilities,
    pub permissions: RecipePermissions,
    #[serde(default)]
    pub settings: BTreeMap<String, Setting>,
    #[serde(default)]
    pub search: Vec<RecipeStep>,
    #[serde(default)]
    pub resolve: Vec<RecipeStep>,
}

/// Optional capability overrides; omitted values are derived from the steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecipeCapabilities {
    #[serde(default)]
    pub supports: Option<bool>,
    #[serde(default)]
    pub year_mode: Option<YearMode>,
    #[serde(default)]
    pub aggregate: Option<bool>,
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
    Object {
        default: BTreeMap<String, Value>,
    },
}

/// Steps refer to named values produced by earlier steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NormalizeMode {
    #[default]
    Whitespace,
    Words,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncodeMode {
    #[default]
    QueryPlus,
    QueryComponent,
    PathSegment,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecodeStyle {
    #[default]
    JsonString,
}

/// Generic conditions used by `if` steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecipeCondition {
    Truthy { input: String },
    Empty { input: String },
    Equals { input: String, value: Value },
    Contains { input: String, value: Value },
    Regex { input: String, pattern: String },
    CountGreater { input: String, value: usize },
    All { conditions: Vec<RecipeCondition> },
    Any { conditions: Vec<RecipeCondition> },
    Not { condition: Box<RecipeCondition> },
}

/// Structured extraction of one field from an HTML element.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldSpec {
    /// CSS selector relative to the record element; empty selects the element itself.
    #[serde(default)]
    pub selector: String,
    #[serde(default)]
    pub attribute: Option<String>,
    /// Descendant selectors whose elements are removed before reading text.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Optional regex applied to the extracted text; group 1 (or the whole match) is kept.
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub group: Option<u32>,
}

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
        #[serde(default)]
        message: Option<String>,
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
        /// Name of a value holding the query to smart-match entry titles.
        #[serde(default)]
        query: Option<String>,
        /// Name of a value holding titles to drop.
        #[serde(default)]
        junk: Option<String>,
        /// Matching mode: `smart` (default) or `strict`.
        #[serde(default)]
        mode: Option<String>,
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
        #[serde(default)]
        field: Option<String>,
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
        #[serde(default)]
        title: Option<String>,
    },
    EmitMedia {
        input: String,
        kind: MediaKind,
    },
    Normalize {
        input: String,
        #[serde(default)]
        mode: NormalizeMode,
        output: String,
    },
    Encode {
        input: String,
        #[serde(default)]
        mode: EncodeMode,
        output: String,
    },
    DecodeEscapes {
        input: String,
        #[serde(default)]
        style: DecodeStyle,
        output: String,
    },
    Set {
        value: Value,
        output: String,
    },
    If {
        condition: RecipeCondition,
        then_steps: Vec<RecipeStep>,
        #[serde(default)]
        else_steps: Vec<RecipeStep>,
    },
    Get {
        input: String,
        path: String,
        #[serde(default)]
        default: Option<Box<Value>>,
        output: String,
    },
    Render {
        input: String,
        output: String,
    },
    SelectRecords {
        input: String,
        #[serde(default)]
        group_selector: Option<String>,
        #[serde(default)]
        group_fields: BTreeMap<String, FieldSpec>,
        #[serde(default)]
        item_selector: Option<String>,
        #[serde(default)]
        fields: BTreeMap<String, FieldSpec>,
        output: String,
    },
    Map {
        input: String,
        fields: BTreeMap<String, String>,
        output: String,
    },
    Flatten {
        input: String,
        output: String,
    },
    ParseNumber {
        input: String,
        #[serde(default)]
        field: Option<String>,
        #[serde(default)]
        strip: Option<String>,
        #[serde(default)]
        default: Option<f64>,
        output: String,
    },
    Lookup {
        input: String,
        #[serde(default)]
        field: Option<String>,
        map: BTreeMap<String, Value>,
        #[serde(default)]
        default: Option<Box<Value>>,
        output: String,
    },
    JoinUrl {
        base: String,
        input: String,
        output: String,
    },
    Slice {
        input: String,
        #[serde(default)]
        start: usize,
        #[serde(default)]
        end: Option<usize>,
        output: String,
    },
    Take {
        input: String,
        #[serde(default)]
        index: usize,
        output: String,
    },
    Spread {
        input: String,
    },
    Pluck {
        input: String,
        field: String,
        output: String,
    },
    Fail {
        message: String,
    },
    ResolveChain {
        url: String,
        title: String,
        #[serde(default)]
        referer: Option<String>,
        downloads: String,
        entries: String,
        generic_links: String,
        #[serde(default)]
        junk: Option<String>,
        #[serde(default)]
        watch_pattern: Option<String>,
        #[serde(default = "default_hops")]
        max_hops: u32,
        output: String,
    },
}

fn default_hops() -> u32 {
    10
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputRule {
    NonEmpty,
    FourDigitYear,
    ReleaseYear,
    AlphabeticFirstLetter,
    AsciiFirstLetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FetchFormat {
    Html,
    Json,
}
