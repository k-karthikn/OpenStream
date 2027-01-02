use openstream_core::api::recipe::{
    MAX_CRAWL_PAGES, MAX_MANIFEST_BYTES, MAX_REGEX_LENGTH, MAX_STEPS_PER_PHASE,
};
use openstream_core::recipe::{
    ManifestCompatibilityError, host_matches, load_manifest, valid_host,
};
use semver::Version;
use serde_json::{Value, json};

fn fixture() -> Value {
    json!({
        "schemaVersion": 1,
        "apiVersion": "^1.0",
        "minAppVersion": "0.1.0",
        "id": "fixture",
        "name": "Fixture",
        "version": "1.2.0",
        "description": "Offline fixture",
        "permissions": { "hosts": ["example.invalid"] }
    })
}

fn load(
    value: &Value,
) -> Result<openstream_core::api::recipe::RecipeManifest, ManifestCompatibilityError> {
    load_manifest(&value.to_string(), &Version::new(0, 1, 0))
}

#[test]
fn compatible_manifest_loads() -> Result<(), ManifestCompatibilityError> {
    let manifest = load(&fixture())?;
    assert_eq!(manifest.id, "fixture");
    assert_eq!(manifest.version, Version::new(1, 2, 0));
    Ok(())
}

#[test]
fn reports_version_mismatches() {
    let mut value = fixture();
    value["schemaVersion"] = json!(2);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Schema(2))
    ));
    value = fixture();
    value["apiVersion"] = json!("^2.0");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Api { .. })
    ));
    value = fixture();
    value["minAppVersion"] = json!("0.2.0");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::App { .. })
    ));
}

#[test]
fn reports_schema_errors() {
    let mut value = fixture();
    value["version"] = json!("not-a-version");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Json(_))
    ));
    value = fixture();
    value["unexpected"] = json!(true);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Json(_))
    ));
    assert!(matches!(
        load_manifest("{", &Version::new(0, 1, 0)),
        Err(ManifestCompatibilityError::Json(_))
    ));
}

#[test]
fn rejects_oversized_manifest() {
    let mut value = fixture();
    value["description"] = json!("x".repeat(MAX_MANIFEST_BYTES));
    let error = load_manifest(&format!("{}", value), &Version::new(0, 1, 0))
        .expect_err("oversized manifest must fail");
    assert!(matches!(error, ManifestCompatibilityError::TooLarge { .. }));
}

#[test]
fn validates_header_fields() {
    let mut value = fixture();
    value["id"] = json!("Bad Id");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidId(_))
    ));
    value = fixture();
    value["name"] = json!("  ");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidField(_))
    ));
    value = fixture();
    value["updateUrl"] = json!("http://example.invalid/manifest.json");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidUrl(_))
    ));
    value = fixture();
    value["updateUrl"] = json!("https://example.invalid/manifest.json");
    value["monogram"] = json!("FX");
    value["capabilities"] = json!({"yearMode": "text"});
    assert!(load(&value).is_ok());
    value = fixture();
    value["monogram"] = json!("TOOLONG");
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidField(_))
    ));
}

#[test]
fn validates_hosts_and_requires() {
    let mut value = fixture();
    value["permissions"]["hosts"] = json!(["https://example.invalid/path"]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidHost(_))
    ));
    value = fixture();
    value["permissions"]["hosts"] = json!(["*.example.invalid"]);
    assert!(load(&value).is_ok());
    value = fixture();
    value["requires"] = json!(["fixture"]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidRequires(_))
    ));
    value = fixture();
    value["requires"] = json!(["other", "other"]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidRequires(_))
    ));
    assert!(valid_host("example.com"));
    assert!(valid_host("*.example.com"));
    assert!(!valid_host("Example.com"));
    assert!(!valid_host("example.com/path"));
    assert!(host_matches("example.com", "example.com"));
    assert!(host_matches("*.example.com", "a.example.com"));
    assert!(!host_matches("*.example.com", "example.com"));
}

#[test]
fn validates_settings_schema() {
    let mut value = fixture();
    value["settings"] = json!({"mode": {"type": "enum", "default": "a", "options": ["a", "b"]}});
    assert!(load(&value).is_ok());
    value = fixture();
    value["settings"] = json!({"mode": {"type": "enum", "default": "c", "options": ["a"]}});
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidSetting { .. })
    ));
    value = fixture();
    value["settings"] = json!({"port": {"type": "number", "default": 10, "min": 1, "max": 5}});
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidSetting { .. })
    ));
    value = fixture();
    value["settings"] = json!({"bad key": {"type": "string", "default": "x"}});
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidSetting { .. })
    ));
}

#[test]
fn validates_step_caps_and_patterns() {
    let mut value = fixture();
    value["search"] = json!([{
        "op": "crawl", "input": "url", "entry_selector": "a", "link_selector": "a",
        "max_pages": MAX_CRAWL_PAGES + 1, "max_items": 10, "output": "items"
    }]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Limit {
            field: "crawl.max_pages",
            ..
        })
    ));
    value = fixture();
    value["search"] = json!([{
        "op": "capture", "input": "page", "pattern": "(?i".to_owned() + &"a".repeat(MAX_REGEX_LENGTH),
        "output": "out"
    }]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Limit {
            field: "capture.pattern",
            ..
        })
    ));
    value = fixture();
    value["search"] = json!([
        {"op": "capture", "input": "page", "pattern": "([", "output": "out"}
    ]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidRegex(_))
    ));
    value = fixture();
    value["search"] = json!([
        {"op": "select", "input": "page", "selector": "[", "output": "out"}
    ]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidSelector(_))
    ));
    value = fixture();
    value["search"] = json!(
        (0..=MAX_STEPS_PER_PHASE)
            .map(|_| json!({"op": "emit_results", "input": "items"}))
            .collect::<Vec<_>>()
    );
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::Limit {
            field: "search",
            ..
        })
    ));
    value = fixture();
    value["search"] = json!([
        {"op": "url", "template": "https://example.invalid/{query", "output": "url"}
    ]);
    assert!(matches!(
        load(&value),
        Err(ManifestCompatibilityError::InvalidField(_))
    ));
}
