//! Data transfer objects for the Flutter application.

use openstream_core::config::{Accent, AppPaths, Config, ThemeMode};
use openstream_core::{
    api::Extension,
    http::{HttpDocumentsFactory, HttpPolicy, HttpsClient, ReqwestTransport},
    manager::{ExtensionInfo, ExtensionKind, ExtensionManager, ManagerError},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::Mutex as AsyncMutex;

type SharedManager = AsyncMutex<ExtensionManager>;

static RUNTIME: OnceLock<SharedManager> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct AppUpdateDto {
    pub version: String,
    pub notes: String,
    pub page: String,
}

pub async fn check_app_update(feed: String) -> Result<Option<AppUpdateDto>, String> {
    let installed =
        semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    let release = openstream_core::updates::check_release(&feed, &installed)
        .await
        .map_err(|error| error.to_string())?;
    Ok(release.map(|release| AppUpdateDto {
        version: release.version.to_string(),
        notes: release.notes,
        page: release.page,
    }))
}

pub fn initialize(data: String, cache: String, downloads: String) -> Result<(), String> {
    let transport = Arc::new(ReqwestTransport::new().map_err(|error| error.to_string())?);
    let manager = build_manager(
        &data,
        &cache,
        &downloads,
        transport,
        openstream_extensions_bundle::DEFAULT_RECIPES,
        &[],
    )?;
    RUNTIME
        .set(AsyncMutex::new(manager))
        .map_err(|_| "Already initialized".to_owned())
}

fn build_manager(
    data: &str,
    cache: &str,
    downloads: &str,
    transport: Arc<dyn openstream_core::http::HttpTransport>,
    embedded_recipes: &[&str],
    builtins: &[&dyn Extension],
) -> Result<ExtensionManager, String> {
    let config = Config::load(&PathBuf::from(data).join("settings.json"))
        .map_err(|error| error.to_string())?;
    let paths = AppPaths {
        data: data.into(),
        cache: cache.into(),
        downloads: downloads.into(),
    };
    let policy = HttpPolicy::default();
    let fetcher = HttpsClient::public(transport.clone(), policy.clone());
    let documents = Arc::new(HttpDocumentsFactory::new(transport, policy));
    let app_version =
        semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    ExtensionManager::open(
        config,
        paths,
        app_version,
        embedded_recipes,
        builtins,
        fetcher,
        documents,
    )
    .map_err(|error| error.to_string())
}

fn error_code(error: &ManagerError) -> String {
    error.code().to_owned()
}

#[derive(Debug, Clone)]
pub struct ExtensionDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub monogram: Option<String>,
    pub kind: String,
    pub enabled: bool,
    pub selected: bool,
    pub source_url: Option<String>,
    pub update_url: Option<String>,
    pub missing_requires: Vec<String>,
    pub update_available: Option<String>,
    pub has_previous: bool,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct ExtensionActionResultDto {
    pub ok: bool,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub extension: Option<ExtensionDto>,
}

#[derive(Debug, Clone)]
pub struct UpdateInfoDto {
    pub id: String,
    pub current_version: String,
    pub new_version: String,
}

#[derive(Debug, Clone)]
pub struct ExtensionUpdateResultDto {
    pub id: String,
    pub ok: bool,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub extension: Option<ExtensionDto>,
}

impl ExtensionActionResultDto {
    fn success(info: ExtensionInfo) -> Self {
        Self {
            ok: true,
            error_code: None,
            error_message: None,
            extension: Some(to_extension_dto(&info)),
        }
    }

    fn failure(error: &ManagerError) -> Self {
        Self {
            ok: false,
            error_code: Some(error_code(error)),
            error_message: Some(error.to_string()),
            extension: None,
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error_code: Some("internal".into()),
            error_message: Some(message.into()),
            extension: None,
        }
    }
}

fn to_extension_dto(info: &ExtensionInfo) -> ExtensionDto {
    ExtensionDto {
        id: info.id.clone(),
        name: info.name.clone(),
        description: info.description.clone(),
        version: info.version.to_string(),
        monogram: info.monogram.clone(),
        kind: match info.kind {
            ExtensionKind::Builtin => "builtin",
            ExtensionKind::Recipe => "recipe",
        }
        .into(),
        enabled: info.enabled,
        selected: info.selected,
        source_url: info.source_url.clone(),
        update_url: info.update_url.clone(),
        missing_requires: info.missing_requires.clone(),
        update_available: info.update_available.as_ref().map(ToString::to_string),
        has_previous: info.has_previous,
        status: if info.missing_requires.is_empty() {
            "idle"
        } else {
            "missing_requires"
        }
        .into(),
    }
}

async fn lock_manager() -> Result<tokio::sync::MutexGuard<'static, ExtensionManager>, String> {
    let runtime = RUNTIME.get().ok_or_else(|| "Not initialized".to_owned())?;
    Ok(runtime.lock().await)
}

pub async fn list_extensions() -> Result<Vec<ExtensionDto>, String> {
    let manager = lock_manager().await?;
    Ok(manager.list().iter().map(to_extension_dto).collect())
}

pub async fn set_extension_state(id: String, enabled: bool, selected: bool) -> Result<(), String> {
    let mut manager = lock_manager().await?;
    manager
        .set_state(&id, enabled, selected)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub async fn add_extension(url: String) -> ExtensionActionResultDto {
    let Ok(mut manager) = lock_manager().await else {
        return ExtensionActionResultDto::error("Not initialized");
    };
    match manager.add_extension(&url).await {
        Ok(info) => ExtensionActionResultDto::success(info),
        Err(error) => ExtensionActionResultDto::failure(&error),
    }
}

pub async fn remove_extension(id: String) -> ExtensionActionResultDto {
    let Ok(mut manager) = lock_manager().await else {
        return ExtensionActionResultDto::error("Not initialized");
    };
    match manager.remove_extension(&id) {
        Ok(()) => ExtensionActionResultDto {
            ok: true,
            error_code: None,
            error_message: None,
            extension: manager.info(&id).map(|info| to_extension_dto(&info)),
        },
        Err(error) => ExtensionActionResultDto::failure(&error),
    }
}

pub async fn set_extension_enabled(id: String, enabled: bool) -> ExtensionActionResultDto {
    let Ok(mut manager) = lock_manager().await else {
        return ExtensionActionResultDto::error("Not initialized");
    };
    match manager.set_enabled(&id, enabled) {
        Ok(info) => ExtensionActionResultDto::success(info),
        Err(error) => ExtensionActionResultDto::failure(&error),
    }
}

pub async fn set_extension_selected(id: String, selected: bool) -> ExtensionActionResultDto {
    let Ok(mut manager) = lock_manager().await else {
        return ExtensionActionResultDto::error("Not initialized");
    };
    match manager.set_selected(&id, selected) {
        Ok(info) => ExtensionActionResultDto::success(info),
        Err(error) => ExtensionActionResultDto::failure(&error),
    }
}

pub async fn rollback_extension(id: String) -> ExtensionActionResultDto {
    let Ok(mut manager) = lock_manager().await else {
        return ExtensionActionResultDto::error("Not initialized");
    };
    match manager.rollback_extension(&id) {
        Ok(info) => ExtensionActionResultDto::success(info),
        Err(error) => ExtensionActionResultDto::failure(&error),
    }
}

pub async fn check_extension_updates() -> Result<Vec<UpdateInfoDto>, String> {
    let mut manager = lock_manager().await?;
    Ok(manager
        .check_updates()
        .await
        .into_iter()
        .map(|update| UpdateInfoDto {
            id: update.id,
            current_version: update.current.to_string(),
            new_version: update.available.to_string(),
        })
        .collect())
}

pub async fn update_extensions(ids: Vec<String>) -> Vec<ExtensionUpdateResultDto> {
    let Ok(mut manager) = lock_manager().await else {
        return ids
            .into_iter()
            .map(|id| ExtensionUpdateResultDto {
                id,
                ok: false,
                error_code: Some("internal".into()),
                error_message: Some("Not initialized".into()),
                extension: None,
            })
            .collect();
    };
    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        match manager.update_extension(&id, None).await {
            Ok(info) => results.push(ExtensionUpdateResultDto {
                id,
                ok: true,
                error_code: None,
                error_message: None,
                extension: Some(to_extension_dto(&info)),
            }),
            Err(error) => results.push(ExtensionUpdateResultDto {
                id: id.clone(),
                ok: false,
                error_code: Some(error_code(&error)),
                error_message: Some(error.to_string()),
                extension: manager.info(&id).map(|info| to_extension_dto(&info)),
            }),
        }
    }
    results
}

#[derive(Debug, Clone)]
pub struct SettingsDto {
    pub theme: String,
    pub accent: String,
    pub search_limit: u32,
}

pub fn load_settings(path: String) -> Result<SettingsDto, String> {
    let config = Config::load(Path::new(&path)).map_err(|error| error.to_string())?;
    Ok(to_dto(config))
}

pub async fn save_settings(path: String, settings: SettingsDto) -> Result<(), String> {
    let theme = match settings.theme.as_str() {
        "dark" => ThemeMode::Dark,
        "light" => ThemeMode::Light,
        "system" => ThemeMode::System,
        _ => return Err("Unknown theme".into()),
    };
    let accent = match settings.accent.as_str() {
        "brand" => Accent::Brand,
        "lime" => Accent::Lime,
        "sky" => Accent::Sky,
        "orange" => Accent::Orange,
        "violet" => Accent::Violet,
        "pink" => Accent::Pink,
        "red" => Accent::Red,
        "teal" => Accent::Teal,
        "gold" => Accent::Gold,
        _ => return Err("Unknown accent".into()),
    };
    let target = Path::new(&path);
    let mut guard = match RUNTIME.get() {
        Some(runtime) => Some(runtime.lock().await),
        None => None,
    };
    let is_runtime_path = guard
        .as_ref()
        .is_some_and(|manager| manager.runtime().paths.data.join("settings.json") == target);
    if is_runtime_path {
        if let Some(manager) = guard.as_mut() {
            let mut config = manager.runtime().config.clone();
            config.theme = theme;
            config.accent = accent;
            config.search_limit = settings.search_limit as usize;
            config.save(target).map_err(|error| error.to_string())?;
            manager.runtime_mut().config = config;
        }
    } else {
        let mut config = Config::load(target).map_err(|error| error.to_string())?;
        config.theme = theme;
        config.accent = accent;
        config.search_limit = settings.search_limit as usize;
        config.save(target).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn to_dto(config: Config) -> SettingsDto {
    SettingsDto {
        theme: match config.theme {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::System => "system",
        }
        .into(),
        accent: match config.accent {
            Accent::Brand => "brand",
            Accent::Lime => "lime",
            Accent::Sky => "sky",
            Accent::Orange => "orange",
            Accent::Violet => "violet",
            Accent::Pink => "pink",
            Accent::Red => "red",
            Accent::Teal => "teal",
            Accent::Gold => "gold",
        }
        .into(),
        search_limit: u32::try_from(config.search_limit).unwrap_or(u32::MAX),
    }
}

#[derive(Debug, Clone)]
pub struct SearchItemDto {
    pub title: String,
    pub url: String,
    pub source: String,
    pub year: Option<u16>,
}

#[derive(Debug, Clone)]
pub struct CoverageDto {
    pub source: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SearchResponseDto {
    pub results: Vec<SearchItemDto>,
    pub coverage: Vec<CoverageDto>,
    pub truncated: bool,
}

/// Search the currently selected providers.
pub async fn search(query: String, year: Option<u16>, limit: u32) -> SearchResponseDto {
    let ((sources, errors), configured_limit) = match RUNTIME.get() {
        Some(runtime) => {
            let guard = runtime.lock().await;
            let manager = &*guard;
            (
                manager.runtime().search_plan(),
                manager.runtime().config.search_limit,
            )
        }
        None => ((Vec::new(), Vec::new()), 0),
    };
    let mut response = openstream_core::search::search(
        sources,
        &query,
        year,
        (limit as usize).min(configured_limit),
        Duration::from_secs(15),
    )
    .await;
    response.coverage.extend(errors);
    response.coverage.sort_by(|a, b| a.source.cmp(&b.source));
    SearchResponseDto {
        results: response
            .results
            .into_iter()
            .map(|item| SearchItemDto {
                title: item.title,
                url: item.url,
                source: item.source,
                year: item.year,
            })
            .collect(),
        coverage: response
            .coverage
            .into_iter()
            .map(|item| {
                use openstream_core::search::CoverageStatus;
                let (status, message) = match item.status {
                    CoverageStatus::Ok => ("ok", None),
                    CoverageStatus::Timeout => ("timeout", None),
                    CoverageStatus::Error(message) => ("error", Some(message)),
                };
                CoverageDto {
                    source: item.source,
                    status: status.into(),
                    message,
                }
            })
            .collect(),
        truncated: response.truncated,
    }
}

#[derive(Debug, Clone)]
pub struct MediaDto {
    pub url: String,
    pub title: String,
    pub kind: String,
    pub headers_required: bool,
}

pub async fn resolve(item: SearchItemDto) -> Result<Option<MediaDto>, String> {
    let result = openstream_core::api::SearchResult {
        title: item.title,
        url: item.url,
        source: item.source,
        year: item.year,
        referer: None,
        kind: None,
        score: 0.0,
    };
    let (provider, context) = {
        let manager = lock_manager().await?;
        manager
            .runtime()
            .resolve_source(&result)
            .map_err(|e| e.to_string())?
    };
    let request = provider
        .resolve(&context, &result)
        .await
        .map_err(|e| e.to_string())?;
    Ok(request.map(|request| MediaDto {
        url: request.url,
        title: request.title,
        kind: match request.kind {
            openstream_core::api::MediaKind::Media => "media",
            openstream_core::api::MediaKind::Stream => "stream",
            openstream_core::api::MediaKind::Magnet => "magnet",
        }
        .into(),
        headers_required: request.referer.is_some() || !request.headers.is_empty(),
    }))
}

use openstream_core::api::{ExtensionContext, FlowOutcome, SearchProvider};
use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

struct FlowSession {
    provider: Arc<dyn SearchProvider>,
    context: ExtensionContext,
    continuation: serde_json::Value,
}

static FLOWS: OnceLock<Mutex<HashMap<u32, FlowSession>>> = OnceLock::new();
static NEXT_FLOW: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone)]
pub struct ChoiceDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct FlowDto {
    pub kind: String,
    pub media: Option<MediaDto>,
    pub title: Option<String>,
    pub options: Vec<ChoiceDto>,
    pub token: Option<u32>,
}

pub async fn begin_flow(item: SearchItemDto) -> Result<FlowDto, String> {
    let result = openstream_core::api::SearchResult {
        title: item.title,
        url: item.url,
        source: item.source,
        year: item.year,
        referer: None,
        kind: None,
        score: 0.0,
    };
    let (provider, context) = {
        let manager = lock_manager().await?;
        manager
            .runtime()
            .resolve_source(&result)
            .map_err(|e| e.to_string())?
    };
    let flow = provider
        .resolve_flow(&context, &result)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or(FlowOutcome::Cancelled);
    flow_dto(flow, provider, context)
}

pub async fn continue_flow(token: u32, choice: String) -> Result<FlowDto, String> {
    let session = FLOWS
        .get_or_init(Default::default)
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&token)
        .ok_or("Unknown flow")?;
    let flow = session
        .provider
        .resume_flow(&session.context, session.continuation, &choice)
        .await
        .map_err(|e| e.to_string())?;
    flow_dto(flow, session.provider, session.context)
}

pub fn cancel_flow(token: u32) -> Result<(), String> {
    FLOWS
        .get_or_init(Default::default)
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&token);
    Ok(())
}

fn flow_dto(
    flow: FlowOutcome,
    provider: Arc<dyn SearchProvider>,
    context: ExtensionContext,
) -> Result<FlowDto, String> {
    match flow {
        FlowOutcome::Ready { request } => Ok(FlowDto {
            kind: "ready".into(),
            media: Some(MediaDto {
                url: request.url,
                title: request.title,
                kind: match request.kind {
                    openstream_core::api::MediaKind::Media => "media",
                    openstream_core::api::MediaKind::Stream => "stream",
                    openstream_core::api::MediaKind::Magnet => "magnet",
                }
                .into(),
                headers_required: request.referer.is_some() || !request.headers.is_empty(),
            }),
            title: None,
            options: vec![],
            token: None,
        }),
        FlowOutcome::Choice {
            prompt,
            continuation,
        } => {
            let token = NEXT_FLOW.fetch_add(1, Ordering::Relaxed);
            FLOWS
                .get_or_init(Default::default)
                .lock()
                .map_err(|e| e.to_string())?
                .insert(
                    token,
                    FlowSession {
                        provider,
                        context,
                        continuation,
                    },
                );
            Ok(FlowDto {
                kind: "choice".into(),
                media: None,
                title: Some(prompt.title),
                options: prompt
                    .options
                    .into_iter()
                    .map(|option| ChoiceDto {
                        id: option.id,
                        label: option.label,
                    })
                    .collect(),
                token: Some(token),
            })
        }
        FlowOutcome::Cancelled => Ok(FlowDto {
            kind: "cancelled".into(),
            media: None,
            title: None,
            options: vec![],
            token: None,
        }),
    }
}

use openstream_core::download::{DownloadEvent, open_http_media};

#[derive(Debug, Clone)]
pub struct DownloadDto {
    pub id: u64,
    pub title: String,
    pub state: String,
    pub bytes: u64,
    pub path: Option<String>,
    pub error: Option<String>,
}

use crate::download_state::DOWNLOADS;

/// Start a direct media download in the app's downloads directory.
pub async fn start_download(url: String, title: String) -> Result<u64, String> {
    let directory = {
        let manager = lock_manager().await?;
        manager.runtime().paths.downloads.clone()
    };
    let reader = open_http_media(&url).await.map_err(|e| e.to_string())?;
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|e| e.to_string())?;
    let stem: String = title
        .chars()
        .take(100)
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if stem.is_empty() { "download" } else { &stem };
    let extension = url
        .split(['?', '#'])
        .next()
        .and_then(|path| path.rsplit('/').next())
        .and_then(|name| name.rsplit_once('.').map(|(_, ext)| ext))
        .filter(|ext| {
            !ext.is_empty() && ext.len() <= 8 && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        })
        .unwrap_or("media");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let destination = directory.join(format!("{stem}_{stamp}.{extension}"));
    let mut downloads = DOWNLOADS
        .get_or_init(Default::default)
        .lock()
        .map_err(|e| e.to_string())?;
    let mut events = downloads.manager.subscribe();
    let id = downloads.manager.start(reader, destination);
    downloads.entries.insert(
        id,
        DownloadDto {
            id,
            title,
            state: "downloading".into(),
            bytes: 0,
            path: None,
            error: None,
        },
    );
    tokio::spawn(async move {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            };
            let event_id = match &event {
                DownloadEvent::Progress { id, .. }
                | DownloadEvent::Complete { id, .. }
                | DownloadEvent::Cancelled { id }
                | DownloadEvent::Failed { id, .. } => *id,
            };
            if event_id != id {
                continue;
            }
            let Some(service) = DOWNLOADS.get() else {
                break;
            };
            let Ok(mut downloads) = service.lock() else {
                break;
            };
            let Some(entry) = downloads.entries.get_mut(&id) else {
                break;
            };
            let terminal = match event {
                DownloadEvent::Progress { bytes, .. } => {
                    entry.bytes = bytes;
                    false
                }
                DownloadEvent::Complete { path, .. } => {
                    entry.state = "complete".into();
                    entry.path = Some(path.to_string_lossy().into_owned());
                    true
                }
                DownloadEvent::Cancelled { .. } => {
                    entry.state = "cancelled".into();
                    true
                }
                DownloadEvent::Failed { message, .. } => {
                    entry.state = "failed".into();
                    entry.error = Some(message);
                    true
                }
            };
            if terminal {
                downloads.manager.finish(id);
                break;
            }
        }
    });
    Ok(id)
}

pub fn list_downloads() -> Result<Vec<DownloadDto>, String> {
    let downloads = DOWNLOADS
        .get_or_init(Default::default)
        .lock()
        .map_err(|e| e.to_string())?;
    Ok(downloads.entries.values().cloned().collect())
}

pub fn cancel_download(id: u64) -> Result<bool, String> {
    let mut downloads = DOWNLOADS
        .get_or_init(Default::default)
        .lock()
        .map_err(|e| e.to_string())?;
    Ok(downloads.manager.cancel(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openstream_core::{
        api::{ExtError, ExtResult, Extension, ExtensionManifest, Registry},
        http::{HttpTransport, RawResponse},
    };
    use semver::{Version, VersionReq};
    use std::{
        collections::HashMap,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    type Route = (u16, Option<String>, Vec<u8>);

    struct MockTransport {
        routes: std::sync::Mutex<HashMap<String, Route>>,
    }

    impl MockTransport {
        fn new(routes: &[(&str, &str)]) -> Arc<Self> {
            Arc::new(Self {
                routes: std::sync::Mutex::new(
                    routes
                        .iter()
                        .map(|(url, body)| {
                            ((*url).to_owned(), (200, None, body.as_bytes().to_vec()))
                        })
                        .collect(),
                ),
            })
        }

        fn set(&self, url: &str, body: &str) {
            self.routes
                .lock()
                .expect("routes")
                .insert(url.to_owned(), (200, None, body.as_bytes().to_vec()));
        }
    }

    #[async_trait::async_trait]
    impl HttpTransport for MockTransport {
        async fn get(&self, url: &str, max_bytes: usize) -> ExtResult<RawResponse> {
            let guard = self
                .routes
                .lock()
                .map_err(|error| ExtError::Http(error.to_string()))?;
            let (status, location, body) = guard
                .get(url)
                .cloned()
                .ok_or_else(|| ExtError::Http(format!("No mock route for {url}")))?;
            if body.len() > max_bytes {
                return Err(ExtError::ResponseTooLarge(max_bytes));
            }
            Ok(RawResponse {
                status,
                location,
                content_type: None,
                body,
            })
        }
    }

    struct Builtin(ExtensionManifest);

    impl Extension for Builtin {
        fn manifest(&self) -> &ExtensionManifest {
            &self.0
        }

        fn register(&self, _: &mut Registry) -> ExtResult<()> {
            Ok(())
        }
    }

    fn manifest(id: &str, version: &str, extra: &str) -> String {
        format!(
            r#"{{"schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
            "id":"{id}","name":"Name {id}","version":"{version}","description":"Fixture",
            "monogram":"FX","updateUrl":"https://updates.invalid/{id}.json",
            {extra}"permissions":{{"hosts":["source.invalid"]}}}}"#
        )
    }

    #[tokio::test]
    async fn extension_management_round_trip_over_mock_http()
    -> Result<(), Box<dyn std::error::Error>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let root: PathBuf = std::env::temp_dir().join(format!(
            "openstream-bridge-api-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let data = root.join("data");
        let cache = root.join("cache");
        let downloads = root.join("downloads");
        let url = "https://recipes.invalid/fixture.json";
        let update_url = "https://updates.invalid/fixture.json";
        let transport = MockTransport::new(&[
            (url, &manifest("fixture", "1.0.0", "")),
            (update_url, &manifest("fixture", "1.0.0", "")),
            (
                "https://recipes.invalid/group.json",
                &manifest("group", "1.0.0", r#""requires":["dep"],"#),
            ),
        ]);
        let builtin = Builtin(ExtensionManifest {
            id: "builtin".into(),
            name: "Built-in".into(),
            version: Version::new(1, 0, 0),
            api: VersionReq::parse("^1.0")?,
            description: "Built-in fixture".into(),
            monogram: Some("BI".into()),
            settings: Default::default(),
        });
        let manager = build_manager(
            data.to_str().ok_or("path")?,
            cache.to_str().ok_or("path")?,
            downloads.to_str().ok_or("path")?,
            transport.clone(),
            &[],
            &[&builtin],
        )?;
        RUNTIME
            .set(AsyncMutex::new(manager))
            .map_err(|_| "already initialized")?;

        let listed = list_extensions().await?;
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].kind, "builtin");

        let bad_url = add_extension("http://recipes.invalid/fixture.json".into()).await;
        assert!(!bad_url.ok);
        assert_eq!(bad_url.error_code.as_deref(), Some("invalid_url"));

        let added = add_extension(url.into()).await;
        assert!(added.ok, "{:?}", added.error_code);
        let added = added.extension.ok_or("missing extension")?;
        assert_eq!(added.id, "fixture");
        assert_eq!(added.kind, "recipe");
        assert_eq!(added.monogram.as_deref(), Some("FX"));
        assert_eq!(added.source_url.as_deref(), Some(url));
        assert!(added.enabled && added.selected);
        assert_eq!(added.status, "idle");

        let duplicate = add_extension(url.into()).await;
        assert!(!duplicate.ok);
        assert_eq!(duplicate.error_code.as_deref(), Some("duplicate"));

        let disabled = set_extension_enabled("fixture".into(), false).await;
        assert!(disabled.ok);
        let disabled = disabled.extension.ok_or("missing extension")?;
        assert!(!disabled.enabled && !disabled.selected);
        let enabled = set_extension_enabled("fixture".into(), true).await;
        assert!(enabled.ok);
        let deselected = set_extension_selected("fixture".into(), false).await;
        assert!(deselected.ok);
        assert!(!deselected.extension.ok_or("missing")?.selected);

        let checking = check_extension_updates().await?;
        assert!(checking.is_empty());
        transport.set(update_url, &manifest("fixture", "1.1.0", ""));
        let updates = check_extension_updates().await?;
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].current_version, "1.0.0");
        assert_eq!(updates[0].new_version, "1.1.0");
        let listed = list_extensions().await?;
        let fixture = listed
            .iter()
            .find(|extension| extension.id == "fixture")
            .ok_or("fixture missing")?;
        assert_eq!(fixture.update_available.as_deref(), Some("1.1.0"));

        let results = update_extensions(vec!["fixture".into(), "builtin".into()]).await;
        assert_eq!(results.len(), 2);
        assert!(results[0].ok);
        assert_eq!(
            results[0]
                .extension
                .as_ref()
                .map(|item| item.version.as_str()),
            Some("1.1.0")
        );
        assert!(!results[1].ok);
        assert_eq!(results[1].error_code.as_deref(), Some("builtin_immutable"));

        let remove_builtin = remove_extension("builtin".into()).await;
        assert_eq!(
            remove_builtin.error_code.as_deref(),
            Some("builtin_immutable")
        );
        let rolled_back = rollback_extension("fixture".into()).await;
        assert!(rolled_back.ok);
        assert_eq!(
            rolled_back.extension.map(|item| item.version),
            Some("1.0.0".to_owned())
        );
        let removed = remove_extension("fixture".into()).await;
        assert!(removed.ok);
        let missing = remove_extension("fixture".into()).await;
        assert_eq!(missing.error_code.as_deref(), Some("not_found"));

        let group = add_extension("https://recipes.invalid/group.json".into()).await;
        assert!(group.ok);
        let group = group.extension.ok_or("missing group")?;
        assert_eq!(group.missing_requires, vec!["dep".to_owned()]);
        assert!(!group.selected);
        assert_eq!(group.status, "missing_requires");
        let select = set_extension_selected("group".into(), true).await;
        assert_eq!(select.error_code.as_deref(), Some("missing_requires"));

        let persisted = std::fs::read_to_string(data.join("settings.json"))?;
        assert!(persisted.contains("group"));
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }

    #[test]
    fn fresh_install_seeds_bundle_defaults() -> Result<(), Box<dyn std::error::Error>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let root: PathBuf = std::env::temp_dir().join(format!(
            "openstream-bridge-bundle-seed-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let data = root.join("data");
        let cache = root.join("cache");
        let downloads = root.join("downloads");
        let transport = MockTransport::new(&[]);
        let manager = build_manager(
            data.to_str().ok_or("bad data path")?,
            cache.to_str().ok_or("bad cache path")?,
            downloads.to_str().ok_or("bad downloads path")?,
            transport,
            openstream_extensions_bundle::DEFAULT_RECIPES,
            &[],
        )?;
        let catalog: Vec<serde_json::Value> =
            serde_json::from_str(openstream_extensions_bundle::CATALOG)?;
        let mut expected_ids: Vec<String> = catalog
            .iter()
            .filter_map(|entry| entry.get("id").and_then(serde_json::Value::as_str))
            .map(str::to_owned)
            .collect();
        expected_ids.sort();
        let listed = manager.list();
        let mut actual_ids: Vec<String> = listed.iter().map(|item| item.id.clone()).collect();
        actual_ids.sort();
        assert!(!actual_ids.is_empty());
        assert_eq!(actual_ids, expected_ids);
        for item in listed {
            assert!(
                item.missing_requires.is_empty(),
                "seeded recipe {} has missing requires: {:?}",
                item.id,
                item.missing_requires
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        Ok(())
    }
}
