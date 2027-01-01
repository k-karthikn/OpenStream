use openstream_core::recipe::{ManifestCompatibilityError, load_manifest};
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
