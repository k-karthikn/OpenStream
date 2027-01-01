//! Recipe deserialization and application compatibility checks.

use crate::api::{
    EXTENSION_API_VERSION,
    recipe::{RECIPE_SCHEMA_VERSION, RecipeManifest},
};
use semver::Version;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ManifestCompatibilityError {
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
}

/// Decode a recipe using the public schema and check compatibility with this app.
pub fn load_manifest(
    json: &str,
    app_version: &Version,
) -> Result<RecipeManifest, ManifestCompatibilityError> {
    let manifest: RecipeManifest = serde_json::from_str(json)?;
    validate_compatibility(&manifest, app_version)?;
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
