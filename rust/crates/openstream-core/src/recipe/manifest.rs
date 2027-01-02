//! Strict recipe manifest validation and application compatibility checks.

use crate::api::{
    EXTENSION_API_VERSION,
    recipe::{
        MAX_CRAWL_PAGES, MAX_DESCRIPTION_LENGTH, MAX_HOSTS, MAX_ICON_LENGTH, MAX_ITEMS,
        MAX_MANIFEST_BYTES, MAX_NAME_LENGTH, MAX_RECORD_FIELDS, MAX_REGEX_LENGTH, MAX_REQUIRES,
        MAX_SELECTOR_LENGTH, MAX_SETTINGS, MAX_STEPS_PER_PHASE, MAX_TEMPLATE_LENGTH,
        RECIPE_SCHEMA_VERSION, RecipeManifest, RecipeStep, Setting,
    },
    valid_id,
};
use regex::Regex;
use scraper::Selector;
use semver::Version;
use std::collections::BTreeSet;
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum ManifestCompatibilityError {
    #[error("recipe manifest is {size} bytes, limit is {limit}")]
    TooLarge { size: usize, limit: usize },
    #[error("invalid recipe JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported recipe schema version {0}")]
    Schema(u32),
    #[error("recipe requires extension API {required}, current version is {current}")]
    Api { required: String, current: Version },
    #[error("recipe requires app version {required} or later, current version is {current}")]
    App { required: Version, current: Version },
    #[error("invalid application extension API version: {0}")]
    ApiVersion(#[from] semver::Error),
    #[error("invalid recipe id: {0}")]
    InvalidId(String),
    #[error("invalid recipe field: {0}")]
    InvalidField(String),
    #[error("recipe field {field} is {value}, limit is {limit}")]
    Limit {
        field: &'static str,
        value: usize,
        limit: usize,
    },
    #[error("invalid host permission: {0}")]
    InvalidHost(String),
    #[error("invalid HTTPS URL: {0}")]
    InvalidUrl(String),
    #[error("invalid regex pattern: {0}")]
    InvalidRegex(String),
    #[error("invalid CSS selector: {0}")]
    InvalidSelector(String),
    #[error("invalid setting {key}: {reason}")]
    InvalidSetting { key: String, reason: String },
    #[error("invalid dependency: {0}")]
    InvalidRequires(String),
}

/// Decode and strictly validate a recipe manifest against the schema and app version.
pub fn load_manifest(
    json: &str,
    app_version: &Version,
) -> Result<RecipeManifest, ManifestCompatibilityError> {
    if json.len() > MAX_MANIFEST_BYTES {
        return Err(ManifestCompatibilityError::TooLarge {
            size: json.len(),
            limit: MAX_MANIFEST_BYTES,
        });
    }
    let manifest: RecipeManifest = serde_json::from_str(json)?;
    validate_compatibility(&manifest, app_version)?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Check whether the app can interpret the recipe's declared versions.
pub fn validate_compatibility(
    manifest: &RecipeManifest,
    app_version: &Version,
) -> Result<(), ManifestCompatibilityError> {
    if manifest.schema_version != RECIPE_SCHEMA_VERSION {
        return Err(ManifestCompatibilityError::Schema(manifest.schema_version));
    }
    let api_version = Version::parse(EXTENSION_API_VERSION)?;
    if !manifest.api_version.matches(&api_version) {
        return Err(ManifestCompatibilityError::Api {
            required: manifest.api_version.to_string(),
            current: api_version,
        });
    }
    if app_version < &manifest.min_app_version {
        return Err(ManifestCompatibilityError::App {
            required: manifest.min_app_version.clone(),
            current: app_version.clone(),
        });
    }
    Ok(())
}

/// Validate structural rules and safety limits independent of the app version.
pub fn validate_manifest(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    validate_header(manifest)?;
    validate_permissions(manifest)?;
    validate_dependencies(manifest)?;
    validate_settings(manifest)?;
    validate_steps(manifest)?;
    Ok(())
}

fn validate_header(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    if manifest.id.len() > 64 || !valid_id(&manifest.id) {
        return Err(ManifestCompatibilityError::InvalidId(manifest.id.clone()));
    }
    let name = manifest.name.trim();
    if name.is_empty() {
        return Err(ManifestCompatibilityError::InvalidField(
            "name must not be empty".into(),
        ));
    }
    if manifest.name.chars().count() > MAX_NAME_LENGTH {
        return Err(ManifestCompatibilityError::Limit {
            field: "name",
            value: manifest.name.chars().count(),
            limit: MAX_NAME_LENGTH,
        });
    }
    if manifest.description.chars().count() > MAX_DESCRIPTION_LENGTH {
        return Err(ManifestCompatibilityError::Limit {
            field: "description",
            value: manifest.description.chars().count(),
            limit: MAX_DESCRIPTION_LENGTH,
        });
    }
    if let Some(icon) = &manifest.icon {
        if icon.len() > MAX_ICON_LENGTH {
            return Err(ManifestCompatibilityError::Limit {
                field: "icon",
                value: icon.len(),
                limit: MAX_ICON_LENGTH,
            });
        }
        if icon.trim().is_empty() || icon.chars().any(char::is_control) {
            return Err(ManifestCompatibilityError::InvalidField(
                "icon must be a non-empty printable string".into(),
            ));
        }
    }
    if let Some(monogram) = &manifest.monogram {
        let count = monogram.chars().count();
        if count == 0 || count > 4 || monogram.chars().any(char::is_control) {
            return Err(ManifestCompatibilityError::InvalidField(
                "monogram must be 1 to 4 printable characters".into(),
            ));
        }
    }
    if let Some(update_url) = &manifest.update_url {
        validate_https_url(update_url)?;
    }
    Ok(())
}

fn validate_permissions(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    if manifest.permissions.hosts.len() > MAX_HOSTS {
        return Err(ManifestCompatibilityError::Limit {
            field: "permissions.hosts",
            value: manifest.permissions.hosts.len(),
            limit: MAX_HOSTS,
        });
    }
    for host in &manifest.permissions.hosts {
        if !valid_host(host) {
            return Err(ManifestCompatibilityError::InvalidHost(host.clone()));
        }
    }
    Ok(())
}

fn validate_dependencies(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    if manifest.requires.len() > MAX_REQUIRES {
        return Err(ManifestCompatibilityError::Limit {
            field: "requires",
            value: manifest.requires.len(),
            limit: MAX_REQUIRES,
        });
    }
    let mut seen = BTreeSet::new();
    for id in &manifest.requires {
        if !valid_id(id) || id.len() > 64 {
            return Err(ManifestCompatibilityError::InvalidRequires(id.clone()));
        }
        if id == &manifest.id {
            return Err(ManifestCompatibilityError::InvalidRequires(
                "recipe cannot require itself".into(),
            ));
        }
        if !seen.insert(id) {
            return Err(ManifestCompatibilityError::InvalidRequires(format!(
                "duplicate dependency {id}"
            )));
        }
    }
    Ok(())
}

fn validate_settings(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    if manifest.settings.len() > MAX_SETTINGS {
        return Err(ManifestCompatibilityError::Limit {
            field: "settings",
            value: manifest.settings.len(),
            limit: MAX_SETTINGS,
        });
    }
    for (key, setting) in &manifest.settings {
        if !valid_id(key) {
            return Err(invalid_setting(key, "invalid setting key"));
        }
        match setting {
            Setting::String { default } => {
                if default.len() > 1024 {
                    return Err(invalid_setting(key, "default string is too long"));
                }
            }
            Setting::Boolean { .. } => {}
            Setting::Number { default, min, max } => {
                if !default.is_finite()
                    || min.is_some_and(|v| !v.is_finite())
                    || max.is_some_and(|v| !v.is_finite())
                {
                    return Err(invalid_setting(key, "numbers must be finite"));
                }
                if let (Some(min), Some(max)) = (min, max)
                    && min > max
                {
                    return Err(invalid_setting(key, "min exceeds max"));
                }
                if min.is_some_and(|min| *default < min) || max.is_some_and(|max| *default > max) {
                    return Err(invalid_setting(key, "default is outside min/max"));
                }
            }
            Setting::Strings { default } => {
                if default.len() > 100 || default.iter().any(|value| value.len() > 256) {
                    return Err(invalid_setting(key, "default list is too large"));
                }
            }
            Setting::Enum { default, options } => {
                if options.is_empty() || options.len() > 64 {
                    return Err(invalid_setting(key, "options must contain 1 to 64 entries"));
                }
                let mut seen = BTreeSet::new();
                for option in options {
                    if option.is_empty() || option.len() > 128 {
                        return Err(invalid_setting(key, "invalid enum option"));
                    }
                    if !seen.insert(option) {
                        return Err(invalid_setting(key, "duplicate enum option"));
                    }
                }
                if !options.contains(default) {
                    return Err(invalid_setting(key, "default is not an option"));
                }
            }
        }
    }
    Ok(())
}

fn validate_steps(manifest: &RecipeManifest) -> Result<(), ManifestCompatibilityError> {
    validate_phase("search", &manifest.search)?;
    validate_phase("resolve", &manifest.resolve)?;
    Ok(())
}

fn validate_phase(
    phase: &'static str,
    steps: &[RecipeStep],
) -> Result<(), ManifestCompatibilityError> {
    if steps.len() > MAX_STEPS_PER_PHASE {
        return Err(ManifestCompatibilityError::Limit {
            field: phase,
            value: steps.len(),
            limit: MAX_STEPS_PER_PHASE,
        });
    }
    for step in steps {
        validate_step(step)?;
    }
    Ok(())
}

fn validate_step(step: &RecipeStep) -> Result<(), ManifestCompatibilityError> {
    match step {
        RecipeStep::Record { fields, output } => {
            validate_value_name(output)?;
            if fields.len() > MAX_RECORD_FIELDS {
                return Err(ManifestCompatibilityError::Limit {
                    field: "record.fields",
                    value: fields.len(),
                    limit: MAX_RECORD_FIELDS,
                });
            }
            for (key, template) in fields {
                validate_value_name(key)?;
                validate_template(template)?;
            }
        }
        RecipeStep::ParseJson { input, output } | RecipeStep::JsonPath { input, output, .. } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::Url { template, output } | RecipeStep::Format { template, output } => {
            validate_value_name(output)?;
            validate_template(template)?;
        }
        RecipeStep::Validate { input, .. } => validate_value_name(input)?,
        RecipeStep::Fetch { input, output, .. } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::Crawl {
            input,
            entry_selector,
            link_selector,
            next_selector,
            max_pages,
            max_items,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            validate_selector(entry_selector)?;
            validate_selector(link_selector)?;
            if let Some(selector) = next_selector {
                validate_selector(selector)?;
            }
            if *max_pages == 0 || *max_pages > MAX_CRAWL_PAGES {
                return Err(ManifestCompatibilityError::Limit {
                    field: "crawl.max_pages",
                    value: *max_pages as usize,
                    limit: MAX_CRAWL_PAGES as usize,
                });
            }
            if *max_items == 0 || *max_items > MAX_ITEMS {
                return Err(ManifestCompatibilityError::Limit {
                    field: "crawl.max_items",
                    value: *max_items as usize,
                    limit: MAX_ITEMS as usize,
                });
            }
        }
        RecipeStep::Select {
            input,
            selector,
            output,
            ..
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            validate_selector(selector)?;
        }
        RecipeStep::Capture {
            input,
            pattern,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if pattern.len() > MAX_REGEX_LENGTH {
                return Err(ManifestCompatibilityError::Limit {
                    field: "capture.pattern",
                    value: pattern.len(),
                    limit: MAX_REGEX_LENGTH,
                });
            }
            Regex::new(pattern)
                .map_err(|_| ManifestCompatibilityError::InvalidRegex(pattern.clone()))?;
        }
        RecipeStep::Filter {
            input, predicate, ..
        } => {
            validate_value_name(input)?;
            if !matches!(predicate.as_str(), "equals" | "contains") {
                return Err(ManifestCompatibilityError::InvalidField(format!(
                    "unknown filter predicate: {predicate}"
                )));
            }
        }
        RecipeStep::Sort {
            input, key, output, ..
        }
        | RecipeStep::Group { input, key, output }
        | RecipeStep::Dedupe { input, key, output } => {
            validate_value_name(input)?;
            validate_value_name(key)?;
            validate_value_name(output)?;
        }
        RecipeStep::Limit {
            input,
            count,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if *count > MAX_ITEMS {
                return Err(ManifestCompatibilityError::Limit {
                    field: "limit.count",
                    value: *count as usize,
                    limit: MAX_ITEMS as usize,
                });
            }
        }
        RecipeStep::EmitResults { input } => validate_value_name(input)?,
        RecipeStep::Choices { input, label } => {
            validate_value_name(input)?;
            if label.trim().is_empty() {
                return Err(ManifestCompatibilityError::InvalidField(
                    "choice label must not be empty".into(),
                ));
            }
        }
        RecipeStep::EmitMedia { input, .. } => validate_value_name(input)?,
    }
    Ok(())
}

fn validate_value_name(name: &str) -> Result<(), ManifestCompatibilityError> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'));
    if valid {
        Ok(())
    } else {
        Err(ManifestCompatibilityError::InvalidField(format!(
            "invalid value name: {name}"
        )))
    }
}

fn validate_template(template: &str) -> Result<(), ManifestCompatibilityError> {
    if template.len() > MAX_TEMPLATE_LENGTH {
        return Err(ManifestCompatibilityError::Limit {
            field: "template",
            value: template.len(),
            limit: MAX_TEMPLATE_LENGTH,
        });
    }
    let mut rest = template;
    while let Some((_, after)) = rest.split_once('{') {
        let Some((key, tail)) = after.split_once('}') else {
            return Err(ManifestCompatibilityError::InvalidField(
                "unclosed template field".into(),
            ));
        };
        validate_value_name(key)?;
        if tail.contains('{') && !tail.contains('}') {
            return Err(ManifestCompatibilityError::InvalidField(
                "unclosed template field".into(),
            ));
        }
        rest = tail;
    }
    if rest.contains('}') {
        return Err(ManifestCompatibilityError::InvalidField(
            "unmatched template brace".into(),
        ));
    }
    Ok(())
}

fn validate_selector(selector: &str) -> Result<(), ManifestCompatibilityError> {
    if selector.len() > MAX_SELECTOR_LENGTH {
        return Err(ManifestCompatibilityError::Limit {
            field: "selector",
            value: selector.len(),
            limit: MAX_SELECTOR_LENGTH,
        });
    }
    Selector::parse(selector)
        .map_err(|_| ManifestCompatibilityError::InvalidSelector(selector.to_owned()))?;
    Ok(())
}

fn validate_https_url(value: &str) -> Result<(), ManifestCompatibilityError> {
    let url =
        Url::parse(value).map_err(|_| ManifestCompatibilityError::InvalidUrl(value.into()))?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err(ManifestCompatibilityError::InvalidUrl(value.into()));
    }
    Ok(())
}

fn invalid_setting(key: &str, reason: &str) -> ManifestCompatibilityError {
    ManifestCompatibilityError::InvalidSetting {
        key: key.to_owned(),
        reason: reason.to_owned(),
    }
}

/// Hostnames are lowercase labels, optionally prefixed with `*.` for subdomains.
pub fn valid_host(host: &str) -> bool {
    let host = host.strip_prefix("*.").unwrap_or(host);
    if host.is_empty() || host.len() > 253 || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

/// Check whether a URL host is permitted by a recipe allowlist entry.
pub fn host_matches(pattern: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    if let Some(suffix) = pattern.strip_prefix("*.") {
        host.len() > suffix.len()
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
    } else {
        host == pattern
    }
}
