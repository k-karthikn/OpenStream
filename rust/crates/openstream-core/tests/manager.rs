use async_trait::async_trait;
use openstream_core::{
    api::{ExtError, ExtResult, Extension, ExtensionManifest, Registry, recipe::RecipeManifest},
    config::{AppPaths, Config},
    http::{HttpDocumentsFactory, HttpPolicy, HttpTransport, HttpsClient, RawResponse},
    manager::{ExtensionKind, ExtensionManager, ManagerError},
};
use semver::{Version, VersionReq};
use serde_json::json;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct TempDirs {
    root: PathBuf,
    paths: AppPaths,
}

impl TempDirs {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "openstream-manager-{name}-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let paths = AppPaths {
            data: root.join("data"),
            cache: root.join("cache"),
            downloads: root.join("downloads"),
        };
        Self { root, paths }
    }
}

impl Drop for TempDirs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

struct MockTransport {
    routes: Mutex<HashMap<String, String>>,
}

impl MockTransport {
    fn new(routes: &[(&str, String)]) -> Arc<Self> {
        Arc::new(Self {
            routes: Mutex::new(
                routes
                    .iter()
                    .map(|(url, body)| ((*url).to_owned(), body.clone()))
                    .collect(),
            ),
        })
    }

    fn set(&self, url: &str, body: String) {
        self.routes
            .lock()
            .expect("routes")
            .insert(url.to_owned(), body);
    }

    fn remove(&self, url: &str) {
        self.routes.lock().expect("routes").remove(url);
    }
}

#[async_trait]
impl HttpTransport for MockTransport {
    async fn get(&self, url: &str, _max_bytes: usize) -> ExtResult<RawResponse> {
        self.routes
            .lock()
            .expect("routes")
            .get(url)
            .map(|body| RawResponse {
                status: 200,
                location: None,
                content_type: Some("text/html".into()),
                body: body.as_bytes().to_vec(),
            })
            .ok_or_else(|| ExtError::Http(format!("No mock route for {url}")))
    }
}

fn manifest(id: &str, version: &str) -> String {
    manifest_with(id, version, json!({})).to_string()
}

fn manifest_with(id: &str, version: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut value = json!({
        "schemaVersion": 1,
        "apiVersion": "^1.0",
        "minAppVersion": "0.1.0",
        "id": id,
        "name": format!("Name {id}"),
        "version": version,
        "description": "Fixture recipe",
        "monogram": "FX",
        "updateUrl": format!("https://updates.invalid/{id}.json"),
        "permissions": { "hosts": ["source.invalid"] }
    });
    if let (Some(target), Some(extra)) = (value.as_object_mut(), extra.as_object()) {
        for (key, item) in extra {
            target.insert(key.clone(), item.clone());
        }
    }
    value
}

struct Builtin {
    manifest: ExtensionManifest,
}

impl Extension for Builtin {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn register(&self, _: &mut Registry) -> ExtResult<()> {
        Ok(())
    }
}

fn builtin(id: &str) -> Builtin {
    Builtin {
        manifest: ExtensionManifest {
            id: id.into(),
            name: format!("Built-in {id}"),
            version: Version::new(1, 0, 0),
            api: VersionReq::parse("^1.0").expect("req"),
            description: "Built-in fixture".into(),
            monogram: Some("BI".into()),
            settings: Default::default(),
        },
    }
}

fn open(
    paths: &AppPaths,
    transport: Arc<MockTransport>,
    embedded: &[&str],
    builtins: &[&dyn Extension],
) -> ExtensionManager {
    let config = Config::load(&paths.data.join("settings.json")).expect("config");
    let fetcher = HttpsClient::public(transport.clone(), HttpPolicy::default());
    let documents = Arc::new(HttpDocumentsFactory::new(transport, HttpPolicy::default()));
    ExtensionManager::open(
        config,
        paths.clone(),
        Version::new(0, 1, 0),
        embedded,
        builtins,
        fetcher,
        documents,
    )
    .expect("manager")
}

#[tokio::test]
async fn add_persist_and_remove_extension() -> Result<(), Box<dyn std::error::Error>> {
    let dirs = TempDirs::new("add");
    let url = "https://recipes.invalid/fixture.json";
    let transport = MockTransport::new(&[(url, manifest("fixture", "1.0.0"))]);
    let mut manager = open(&dirs.paths, transport.clone(), &[], &[]);
    let info = manager.add_extension(url).await?;
    assert_eq!(info.id, "fixture");
    assert_eq!(info.kind, ExtensionKind::Recipe);
    assert_eq!(info.source_url.as_deref(), Some(url));
    assert_eq!(info.monogram.as_deref(), Some("FX"));
    assert!(info.enabled && info.selected);
    assert!(matches!(
        manager.add_extension(url).await,
        Err(ManagerError::Duplicate(id)) if id == "fixture"
    ));

    manager.set_enabled("fixture", false)?;
    let stored = Config::load(&dirs.paths.data.join("settings.json"))?;
    assert!(!stored.extension_states["fixture"].enabled);
    assert!(!stored.extension_states["fixture"].selected);

    let restarted = open(&dirs.paths, transport.clone(), &[], &[]);
    let listed = restarted.list();
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].enabled);
    assert_eq!(listed[0].kind, ExtensionKind::Recipe);

    let cache_dir = dirs.paths.cache.join("fixture");
    std::fs::create_dir_all(&cache_dir)?;
    let mut manager = restarted;
    manager.remove_extension("fixture")?;
    assert!(!dirs.paths.data.join("extensions/fixture").exists());
    assert!(!cache_dir.exists());
    assert!(matches!(
        manager.remove_extension("fixture"),
        Err(ManagerError::NotFound(_))
    ));
    let restarted = open(&dirs.paths, transport, &[], &[]);
    assert!(restarted.list().is_empty());
    Ok(())
}

#[tokio::test]
async fn rejects_invalid_manifests_and_builtin_conflicts() -> Result<(), Box<dyn std::error::Error>>
{
    let dirs = TempDirs::new("invalid");
    let transport = MockTransport::new(&[
        ("https://recipes.invalid/bad.json", "{".into()),
        (
            "https://recipes.invalid/newer.json",
            manifest_with("newer", "1.0.0", json!({"minAppVersion": "9.0.0"})).to_string(),
        ),
        (
            "https://recipes.invalid/builtin.json",
            manifest("builtin", "1.0.0"),
        ),
    ]);
    let builtin = builtin("builtin");
    let mut manager = open(&dirs.paths, transport.clone(), &[], &[&builtin]);
    assert!(matches!(
        manager
            .add_extension("http://recipes.invalid/bad.json")
            .await,
        Err(ManagerError::InvalidUrl(_))
    ));
    assert!(matches!(
        manager
            .add_extension("https://recipes.invalid/missing.json")
            .await,
        Err(ManagerError::Network(_))
    ));
    assert!(matches!(
        manager
            .add_extension("https://recipes.invalid/bad.json")
            .await,
        Err(ManagerError::InvalidManifest(_))
    ));
    assert!(matches!(
        manager
            .add_extension("https://recipes.invalid/newer.json")
            .await,
        Err(ManagerError::Incompatible(_))
    ));
    assert!(matches!(
        manager
            .add_extension("https://recipes.invalid/builtin.json")
            .await,
        Err(ManagerError::Conflict(id)) if id == "builtin"
    ));
    assert!(matches!(
        manager.remove_extension("builtin"),
        Err(ManagerError::BuiltinImmutable(_))
    ));
    assert!(matches!(
        manager.update_extension("builtin", None).await,
        Err(ManagerError::BuiltinImmutable(_))
    ));
    assert!(matches!(
        manager.set_enabled("missing", false),
        Err(ManagerError::NotFound(_))
    ));
    assert_eq!(manager.list().len(), 1);
    assert_eq!(manager.list()[0].kind, ExtensionKind::Builtin);
    Ok(())
}

#[tokio::test]
async fn seeds_embedded_defaults_once() -> Result<(), Box<dyn std::error::Error>> {
    let dirs = TempDirs::new("seed");
    let embedded = manifest("default", "1.0.0");
    let transport = MockTransport::new(&[]);
    let mut manager = open(&dirs.paths, transport.clone(), &[&embedded], &[]);
    let listed = manager.list();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "default");
    assert_eq!(listed[0].kind, ExtensionKind::Recipe);
    assert!(
        dirs.paths
            .data
            .join("extensions/default/manifest.json")
            .is_file()
    );

    manager.remove_extension("default")?;
    let restarted = open(&dirs.paths, transport, &[&embedded], &[]);
    assert!(restarted.list().is_empty());
    Ok(())
}

#[tokio::test]
async fn reports_missing_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    let dirs = TempDirs::new("requires");
    let aggregate_url = "https://recipes.invalid/group.json";
    let transport = MockTransport::new(&[
        (
            aggregate_url,
            manifest_with("group", "1.0.0", json!({"requires": ["dep"]})).to_string(),
        ),
        ("https://recipes.invalid/dep.json", manifest("dep", "1.0.0")),
    ]);
    let mut manager = open(&dirs.paths, transport, &[], &[]);
    let info = manager.add_extension(aggregate_url).await?;
    assert_eq!(info.missing_requires, vec!["dep".to_owned()]);
    assert!(!info.selected);
    assert!(matches!(
        manager.set_selected("group", true),
        Err(ManagerError::MissingRequires(dep)) if dep == "dep"
    ));
    manager
        .add_extension("https://recipes.invalid/dep.json")
        .await?;
    let info = manager.info("group").expect("group");
    assert!(info.missing_requires.is_empty());
    let info = manager.set_selected("group", true)?;
    assert!(info.selected);
    Ok(())
}

#[tokio::test]
async fn updates_with_validation_failure_cancel_and_rollback()
-> Result<(), Box<dyn std::error::Error>> {
    let dirs = TempDirs::new("updates");
    let url = "https://recipes.invalid/update.json";
    let update_url = "https://updates.invalid/update.json";
    let transport = MockTransport::new(&[
        (url, manifest("update", "1.0.0")),
        (update_url, manifest("update", "1.0.0")),
    ]);
    let mut manager = open(&dirs.paths, transport.clone(), &[], &[]);
    manager.add_extension(url).await?;
    assert!(manager.check_updates().await.is_empty());

    transport.set(update_url, manifest("update", "1.1.0"));
    let available = manager.check_updates().await;
    assert_eq!(available.len(), 1);
    assert_eq!(available[0].current, Version::new(1, 0, 0));
    assert_eq!(available[0].available, Version::new(1, 1, 0));
    assert_eq!(
        manager
            .info("update")
            .and_then(|info| info.update_available),
        Some(Version::new(1, 1, 0))
    );

    let cancelled = std::sync::atomic::AtomicBool::new(true);
    assert!(matches!(
        manager.update_extension("update", Some(&cancelled)).await,
        Err(ManagerError::Cancelled(_))
    ));
    assert_eq!(
        manager.info("update").map(|info| info.version),
        Some(Version::new(1, 0, 0))
    );

    transport.set(update_url, "{".into());
    assert!(matches!(
        manager.update_extension("update", None).await,
        Err(ManagerError::InvalidManifest(_))
    ));
    assert_eq!(
        manager.info("update").map(|info| info.version),
        Some(Version::new(1, 0, 0))
    );

    transport.remove(update_url);
    assert!(matches!(
        manager.update_extension("update", None).await,
        Err(ManagerError::Network(_))
    ));
    transport.set(update_url, manifest("update", "1.1.0"));

    let updated = manager.update_extension("update", None).await?;
    assert_eq!(updated.version, Version::new(1, 1, 0));
    assert!(updated.has_previous);
    assert_eq!(updated.update_available, None);
    let disk: RecipeManifest = serde_json::from_str(&std::fs::read_to_string(
        dirs.paths.data.join("extensions/update/manifest.json"),
    )?)?;
    assert_eq!(disk.version, Version::new(1, 1, 0));

    let restarted = open(&dirs.paths, transport.clone(), &[], &[]);
    assert_eq!(
        restarted.info("update").map(|info| info.version),
        Some(Version::new(1, 1, 0))
    );
    let mut manager = restarted;
    let rolled_back = manager.rollback_extension("update")?;
    assert_eq!(rolled_back.version, Version::new(1, 0, 0));
    assert!(!rolled_back.has_previous);
    assert!(matches!(
        manager.rollback_extension("update"),
        Err(ManagerError::NoRollback(_))
    ));

    transport.set(update_url, manifest("update", "1.0.0"));
    assert!(matches!(
        manager.update_extension("update", None).await,
        Err(ManagerError::NoUpdate(_))
    ));
    Ok(())
}
