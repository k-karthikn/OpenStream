//! Registration of extensions and recipes supplied with an application build.

use crate::{
    api::{ExtError, ExtResult, Extension},
    recipe::{Documents, RecipeExtension, load_manifest},
    runtime::Runtime,
};
use semver::Version;
use std::sync::Arc;

/// Register compiled extensions before the embedded recipes they may depend on.
/// The caller supplies document access for recipe execution.
pub fn register_bundle(
    runtime: &mut Runtime,
    builtins: &[&dyn Extension],
    recipes: &[&str],
    app_version: &Version,
    documents: Arc<dyn Documents>,
) -> ExtResult<()> {
    for extension in builtins {
        runtime.register(*extension)?;
    }
    for json in recipes {
        let recipe = load_manifest(json, app_version)
            .map_err(|error| ExtError::InvalidRecipe(error.to_string()))?;
        if builtins
            .iter()
            .any(|entry| entry.manifest().id == recipe.id)
        {
            continue;
        }
        runtime.register(&RecipeExtension::new(recipe, documents.clone()))?;
    }
    Ok(())
}
