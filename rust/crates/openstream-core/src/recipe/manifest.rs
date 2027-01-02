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

fn validate_setting_value(value: &serde_json::Value, depth: usize) -> Result<(), String> {
    if depth > 4 {
        return Err("setting value is nested too deeply".into());
    }
    match value {
        serde_json::Value::String(text) => {
            if text.len() > 1024 {
                return Err("setting string is too long".into());
            }
        }
        serde_json::Value::Array(items) => {
            if items.len() > 100 {
                return Err("setting list is too long".into());
            }
            for item in items {
                validate_setting_value(item, depth + 1)?;
            }
        }
        serde_json::Value::Object(map) => {
            if map.len() > 64 {
                return Err("setting object has too many entries".into());
            }
            for (key, item) in map {
                if key.is_empty() || key.len() > 64 || key.chars().any(char::is_control) {
                    return Err("invalid setting object key".into());
                }
                validate_setting_value(item, depth + 1)?;
            }
        }
        serde_json::Value::Number(number) if !number.as_f64().is_some_and(f64::is_finite) => {
            return Err("numbers must be finite".into());
        }
        _ => {}
    }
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
            Setting::Object { default } => {
                if default.len() > 64 {
                    return Err(invalid_setting(key, "object has too many entries"));
                }
                validate_setting_value(
                    &serde_json::Value::Object(default.clone().into_iter().collect()),
                    0,
                )
                .map_err(|reason| invalid_setting(key, &reason))?;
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
    let mut count = 0;
    validate_step_list(phase, steps, 0, &mut count)
}

fn validate_step_list(
    phase: &'static str,
    steps: &[RecipeStep],
    depth: usize,
    count: &mut usize,
) -> Result<(), ManifestCompatibilityError> {
    if depth > 16 {
        return Err(ManifestCompatibilityError::InvalidField(
            "nested if steps exceed depth 16".into(),
        ));
    }
    for step in steps {
        *count += 1;
        if *count > MAX_STEPS_PER_PHASE {
            return Err(ManifestCompatibilityError::Limit {
                field: phase,
                value: *count,
                limit: MAX_STEPS_PER_PHASE,
            });
        }
        validate_step(step, phase, depth, count)?;
    }
    Ok(())
}

fn validate_step(
    step: &RecipeStep,
    phase: &'static str,
    depth: usize,
    count: &mut usize,
) -> Result<(), ManifestCompatibilityError> {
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
        RecipeStep::Map {
            input,
            fields,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if fields.len() > MAX_RECORD_FIELDS {
                return Err(ManifestCompatibilityError::Limit {
                    field: "map.fields",
                    value: fields.len(),
                    limit: MAX_RECORD_FIELDS,
                });
            }
            for (key, template) in fields {
                validate_value_name(key)?;
                validate_template(template)?;
            }
        }
        RecipeStep::JsonPath {
            input,
            path,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if path.len() > MAX_SELECTOR_LENGTH {
                return Err(ManifestCompatibilityError::Limit {
                    field: "json_path.path",
                    value: path.len(),
                    limit: MAX_SELECTOR_LENGTH,
                });
            }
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
        RecipeStep::ParseJson { input, output }
        | RecipeStep::Normalize { input, output, .. }
        | RecipeStep::Encode { input, output, .. }
        | RecipeStep::DecodeEscapes { input, output, .. }
        | RecipeStep::ParseNumber { input, output, .. }
        | RecipeStep::Flatten { input, output } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::Url { template, output } | RecipeStep::Format { template, output } => {
            validate_value_name(output)?;
            validate_template(template)?;
        }
        RecipeStep::Set { output, .. } => validate_value_name(output)?,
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
            query,
            junk,
            mode,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            validate_selector(entry_selector)?;
            if !link_selector.trim().is_empty() {
                validate_selector(link_selector)?;
            }
            if let Some(selector) = next_selector {
                validate_selector(selector)?;
            }
            if let Some(query) = query {
                validate_value_name(query)?;
            }
            if let Some(junk) = junk {
                validate_value_name(junk)?;
            }
            if let Some(mode) = mode
                && !matches!(mode.as_str(), "smart" | "strict")
            {
                return Err(ManifestCompatibilityError::InvalidField(format!(
                    "unknown crawl mode: {mode}"
                )));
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
        RecipeStep::SelectRecords {
            input,
            group_selector,
            group_fields,
            item_selector,
            fields,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if group_selector.is_none() && item_selector.is_none() {
                return Err(ManifestCompatibilityError::InvalidField(
                    "select_records requires group_selector or item_selector".into(),
                ));
            }
            if let Some(selector) = group_selector {
                validate_selector(selector)?;
            }
            if let Some(selector) = item_selector {
                validate_selector(selector)?;
            }
            validate_fields(group_fields)?;
            validate_fields(fields)?;
        }
        RecipeStep::Filter {
            input,
            predicate,
            value,
            output,
            ..
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if !matches!(
                predicate.as_str(),
                "equals"
                    | "not_equals"
                    | "contains"
                    | "not_contains"
                    | "in"
                    | "not_in"
                    | "matches"
                    | "matches_strict"
                    | "regex"
                    | "path_equals"
                    | "truthy"
                    | "empty"
            ) {
                return Err(ManifestCompatibilityError::InvalidField(format!(
                    "unknown filter predicate: {predicate}"
                )));
            }
            if predicate == "regex"
                && let Some(pattern) = value.as_str()
            {
                validate_filter_regex(pattern)?;
            }
        }
        RecipeStep::Sort {
            input, key, output, ..
        }
        | RecipeStep::Group { input, key, output }
        | RecipeStep::Dedupe { input, key, output } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if key.len() > 64 {
                return Err(ManifestCompatibilityError::InvalidField(
                    "field name is too long".into(),
                ));
            }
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
        RecipeStep::Choices { input, label, .. } => {
            validate_value_name(input)?;
            if label.trim().is_empty() {
                return Err(ManifestCompatibilityError::InvalidField(
                    "choice label must not be empty".into(),
                ));
            }
        }
        RecipeStep::EmitMedia { input, .. } => validate_value_name(input)?,
        RecipeStep::Lookup {
            input,
            field,
            map,
            output,
            ..
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if let Some(field) = field {
                validate_field_name(field)?;
            }
            if map.len() > 64 {
                return Err(ManifestCompatibilityError::InvalidField(
                    "lookup map has too many entries".into(),
                ));
            }
        }
        RecipeStep::JoinUrl {
            base,
            input,
            output,
        } => {
            validate_value_name(base)?;
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::Slice { input, output, .. } | RecipeStep::Take { input, output, .. } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::Spread { input } => validate_value_name(input)?,
        RecipeStep::Pluck {
            input,
            field,
            output,
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            validate_field_name(field)?;
        }
        RecipeStep::Fail { message } => {
            if message.trim().is_empty() || message.len() > 512 {
                return Err(ManifestCompatibilityError::InvalidField(
                    "fail message must be 1 to 512 bytes".into(),
                ));
            }
        }
        RecipeStep::ResolveChain {
            url,
            title,
            referer,
            downloads,
            entries,
            generic_links,
            junk,
            watch_pattern,
            max_hops,
            output,
        } => {
            validate_value_name(url)?;
            validate_value_name(title)?;
            validate_value_name(output)?;
            if let Some(name) = referer {
                validate_value_name(name)?;
            }
            if let Some(name) = junk {
                validate_value_name(name)?;
            }
            for selector in [downloads, entries, generic_links] {
                if !selector.trim().is_empty() {
                    validate_selector(selector)?;
                }
            }
            if let Some(pattern) = watch_pattern
                && !pattern.trim().is_empty()
            {
                if pattern.len() > MAX_REGEX_LENGTH {
                    return Err(ManifestCompatibilityError::Limit {
                        field: "resolve_chain.watch_pattern",
                        value: pattern.len(),
                        limit: MAX_REGEX_LENGTH,
                    });
                }
                Regex::new(pattern)
                    .map_err(|_| ManifestCompatibilityError::InvalidRegex(pattern.clone()))?;
            }
            if *max_hops == 0 || *max_hops > 25 {
                return Err(ManifestCompatibilityError::Limit {
                    field: "resolve_chain.max_hops",
                    value: *max_hops as usize,
                    limit: 25,
                });
            }
        }
        RecipeStep::Get {
            input,
            path,
            output,
            ..
        } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
            if path.is_empty()
                || path.len() > MAX_SELECTOR_LENGTH
                || path.chars().any(char::is_control)
            {
                return Err(ManifestCompatibilityError::InvalidField(
                    "get path must be 1 to 512 printable bytes".into(),
                ));
            }
        }
        RecipeStep::Render { input, output } => {
            validate_value_name(input)?;
            validate_value_name(output)?;
        }
        RecipeStep::If {
            condition,
            then_steps,
            else_steps,
        } => {
            validate_condition(condition)?;
            validate_step_list(phase, then_steps, depth + 1, count)?;
            validate_step_list(phase, else_steps, depth + 1, count)?;
        }
    }
    Ok(())
}

fn validate_fields(
    fields: &std::collections::BTreeMap<String, crate::api::recipe::FieldSpec>,
) -> Result<(), ManifestCompatibilityError> {
    if fields.len() > MAX_RECORD_FIELDS {
        return Err(ManifestCompatibilityError::Limit {
            field: "select_records.fields",
            value: fields.len(),
            limit: MAX_RECORD_FIELDS,
        });
    }
    for (name, spec) in fields {
        validate_value_name(name)?;
        if !spec.selector.trim().is_empty() {
            validate_selector(&spec.selector)?;
        }
        for selector in &spec.exclude {
            validate_selector(selector)?;
        }
        if let Some(pattern) = &spec.pattern {
            if pattern.len() > MAX_REGEX_LENGTH {
                return Err(ManifestCompatibilityError::Limit {
                    field: "select_records.pattern",
                    value: pattern.len(),
                    limit: MAX_REGEX_LENGTH,
                });
            }
            Regex::new(pattern)
                .map_err(|_| ManifestCompatibilityError::InvalidRegex(pattern.clone()))?;
        }
    }
    Ok(())
}

fn validate_condition(
    condition: &crate::api::recipe::RecipeCondition,
) -> Result<(), ManifestCompatibilityError> {
    use crate::api::recipe::RecipeCondition;
    match condition {
        RecipeCondition::Truthy { input } | RecipeCondition::Empty { input } => {
            validate_value_name(input)
        }
        RecipeCondition::Equals { input, .. } | RecipeCondition::Contains { input, .. } => {
            validate_value_name(input)
        }
        RecipeCondition::CountGreater { input, .. } => validate_value_name(input),
        RecipeCondition::Regex { input, pattern } => {
            validate_value_name(input)?;
            if pattern.len() > MAX_REGEX_LENGTH {
                return Err(ManifestCompatibilityError::Limit {
                    field: "condition.pattern",
                    value: pattern.len(),
                    limit: MAX_REGEX_LENGTH,
                });
            }
            Regex::new(pattern)
                .map_err(|_| ManifestCompatibilityError::InvalidRegex(pattern.clone()))?;
            Ok(())
        }
        RecipeCondition::All { conditions } | RecipeCondition::Any { conditions } => {
            for condition in conditions {
                validate_condition(condition)?;
            }
            Ok(())
        }
        RecipeCondition::Not { condition } => validate_condition(condition),
    }
}

fn validate_field_name(name: &str) -> Result<(), ManifestCompatibilityError> {
    if name.len() > 64 || name.is_empty() {
        return Err(ManifestCompatibilityError::InvalidField(format!(
            "invalid field name: {name}"
        )));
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

fn validate_filter_regex(pattern: &str) -> Result<(), ManifestCompatibilityError> {
    if pattern.len() > MAX_REGEX_LENGTH {
        return Err(ManifestCompatibilityError::Limit {
            field: "filter.value",
            value: pattern.len(),
            limit: MAX_REGEX_LENGTH,
        });
    }
    if Regex::new(pattern).is_ok() {
        return Ok(());
    }
    // Templated patterns are rendered from values before matching.
    validate_template(pattern)?;
    let mut sampled = String::with_capacity(pattern.len());
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('{') {
        sampled.push_str(before);
        let Some((_, tail)) = after.split_once('}') else {
            return Err(ManifestCompatibilityError::InvalidRegex(pattern.to_owned()));
        };
        sampled.push('x');
        rest = tail;
    }
    sampled.push_str(rest);
    Regex::new(&sampled)
        .map(|_| ())
        .map_err(|_| ManifestCompatibilityError::InvalidRegex(pattern.to_owned()))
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
