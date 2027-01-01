//! Data transfer objects for the Flutter application.

use openstream_core::config::{Accent, Config, ThemeMode};
use openstream_core::{
    config::{AppPaths, ExtensionState},
    runtime::Runtime,
};
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();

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
    let config = Config::load(&PathBuf::from(&data).join("settings.json"))
        .map_err(|error| error.to_string())?;
    let paths = AppPaths {
        data: data.into(),
        cache: cache.into(),
        downloads: downloads.into(),
    };
    RUNTIME
        .set(Mutex::new(Runtime::new(config, paths)))
        .map_err(|_| "Already initialized".to_owned())
}

#[derive(Debug, Clone)]
pub struct ExtensionDto {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub selected: bool,
}

pub fn list_extensions() -> Result<Vec<ExtensionDto>, String> {
    let runtime = RUNTIME
        .get()
        .ok_or("Not initialized")?
        .lock()
        .map_err(|e| e.to_string())?;
    Ok(runtime
        .extensions()
        .map(|(manifest, state)| ExtensionDto {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.to_string(),
            enabled: state.enabled,
            selected: state.selected,
        })
        .collect())
}

pub fn set_extension_state(id: String, enabled: bool, selected: bool) -> Result<(), String> {
    let mut runtime = RUNTIME
        .get()
        .ok_or("Not initialized")?
        .lock()
        .map_err(|e| e.to_string())?;
    if !runtime.extensions().any(|(manifest, _)| manifest.id == id) {
        return Err("Unknown extension".into());
    }
    let mut config = runtime.config.clone();
    config.extension_states.insert(
        id,
        ExtensionState {
            enabled,
            selected: enabled && selected,
        },
    );
    config
        .save(&runtime.paths.data.join("settings.json"))
        .map_err(|e| e.to_string())?;
    runtime.config = config;
    Ok(())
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

pub fn save_settings(path: String, settings: SettingsDto) -> Result<(), String> {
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
    let mut runtime = RUNTIME
        .get()
        .map(|runtime| runtime.lock().map_err(|error| error.to_string()))
        .transpose()?;
    let is_runtime_path = runtime
        .as_ref()
        .is_some_and(|runtime| runtime.paths.data.join("settings.json") == Path::new(&path));
    let mut config = if is_runtime_path {
        runtime
            .as_ref()
            .map(|runtime| runtime.config.clone())
            .ok_or("Not initialized")?
    } else {
        Config::load(Path::new(&path)).map_err(|error| error.to_string())?
    };
    config.theme = theme;
    config.accent = accent;
    config.search_limit = settings.search_limit as usize;
    config
        .save(Path::new(&path))
        .map_err(|error| error.to_string())?;
    if is_runtime_path && let Some(runtime) = runtime.as_mut() {
        runtime.config = config;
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
    let ((sources, errors), configured_limit) = RUNTIME
        .get()
        .and_then(|runtime| runtime.lock().ok())
        .map(|runtime| (runtime.search_plan(), runtime.config.search_limit))
        .unwrap_or(((Vec::new(), Vec::new()), 0));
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
    let sources = RUNTIME.get().ok_or("Not initialized")?;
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
        let runtime = sources.lock().map_err(|e| e.to_string())?;
        runtime.resolve_source(&result).map_err(|e| e.to_string())?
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
        Arc,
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
        let runtime = RUNTIME
            .get()
            .ok_or("Not initialized")?
            .lock()
            .map_err(|e| e.to_string())?;
        runtime.resolve_source(&result).map_err(|e| e.to_string())?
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
    let directory = RUNTIME
        .get()
        .ok_or("Not initialized")?
        .lock()
        .map_err(|e| e.to_string())?
        .paths
        .downloads
        .clone();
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
