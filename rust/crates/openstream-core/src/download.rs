//! Streaming downloads from a caller-supplied media reader.

use futures_util::TryStreamExt;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    sync::{broadcast, watch},
};
use tokio_util::io::StreamReader;

/// Open a direct media response as a stream for the download manager.
pub async fn open_http_media(
    url: &str,
) -> Result<impl AsyncRead + Unpin + Send + use<>, reqwest::Error> {
    let response = reqwest::get(url).await?.error_for_status()?;
    Ok(StreamReader::new(
        response.bytes_stream().map_err(std::io::Error::other),
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadEvent {
    Progress { id: u64, bytes: u64 },
    Complete { id: u64, path: PathBuf },
    Cancelled { id: u64 },
    Failed { id: u64, message: String },
}

pub struct DownloadManager {
    next_id: AtomicU64,
    cancellations: HashMap<u64, watch::Sender<bool>>,
    events: broadcast::Sender<DownloadEvent>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        let (events, _) = broadcast::channel(128);
        Self {
            next_id: AtomicU64::new(1),
            cancellations: HashMap::new(),
            events,
        }
    }
}

impl DownloadManager {
    pub fn subscribe(&self) -> broadcast::Receiver<DownloadEvent> {
        self.events.subscribe()
    }

    /// The destination is supplied by the caller. The reader can be an HTTP body or a fixture.
    pub fn start<R>(&mut self, reader: R, destination: PathBuf) -> u64
    where
        R: AsyncRead + Unpin + Send + 'static,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (cancel, receiver) = watch::channel(false);
        self.cancellations.insert(id, cancel);
        let events = self.events.clone();
        tokio::spawn(async move {
            let mut partial_name = destination.as_os_str().to_owned();
            partial_name.push(".part");
            let partial = PathBuf::from(partial_name);
            let file = match tokio::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&partial)
                .await
            {
                Ok(file) => file,
                Err(error) => {
                    let _ = events.send(DownloadEvent::Failed {
                        id,
                        message: error.to_string(),
                    });
                    return;
                }
            };
            let outcome =
                transfer(reader, file, &partial, &destination, receiver, &events, id).await;
            let event = match outcome {
                Ok(true) => DownloadEvent::Complete {
                    id,
                    path: destination,
                },
                Ok(false) => {
                    let _ = tokio::fs::remove_file(&partial).await;
                    DownloadEvent::Cancelled { id }
                }
                Err(error) => {
                    let _ = tokio::fs::remove_file(&partial).await;
                    DownloadEvent::Failed {
                        id,
                        message: error.to_string(),
                    }
                }
            };
            let _ = events.send(event);
        });
        id
    }

    pub fn cancel(&mut self, id: u64) -> bool {
        self.cancellations
            .remove(&id)
            .is_some_and(|sender| sender.send(true).is_ok())
    }

    /// Release the cancellation handle after a terminal event.
    pub fn finish(&mut self, id: u64) {
        self.cancellations.remove(&id);
    }
}

async fn transfer<R: AsyncRead + Unpin>(
    mut reader: R,
    mut file: tokio::fs::File,
    partial: &PathBuf,
    destination: &PathBuf,
    mut cancel: watch::Receiver<bool>,
    events: &broadcast::Sender<DownloadEvent>,
    id: u64,
) -> std::io::Result<bool> {
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0;
    loop {
        if *cancel.borrow() {
            return Ok(false);
        }
        let count = tokio::select! {
            _ = cancel.changed() => return Ok(false),
            count = reader.read(&mut buffer) => count?,
        };
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count]).await?;
        bytes += count as u64;
        let _ = events.send(DownloadEvent::Progress { id, bytes });
    }
    file.flush().await?;
    drop(file);
    tokio::fs::rename(partial, destination).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn writes_stream_and_reports_completion() -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("openstream-download-test-{}", std::process::id()));
        let mut manager = DownloadManager::default();
        let mut events = manager.subscribe();
        let id = manager.start(&b"fixture"[..], path.clone());
        loop {
            match events.recv().await? {
                DownloadEvent::Complete { id: completed, .. } => {
                    assert_eq!(completed, id);
                    break;
                }
                DownloadEvent::Failed { message, .. } => return Err(message.into()),
                _ => {}
            }
        }
        assert_eq!(tokio::fs::read(&path).await?, b"fixture");
        manager.finish(id);
        tokio::fs::remove_file(path).await?;
        Ok(())
    }

    #[tokio::test]
    async fn cancellation_reports_terminal_event() -> Result<(), Box<dyn std::error::Error>> {
        let path =
            std::env::temp_dir().join(format!("openstream-cancel-test-{}", std::process::id()));
        let (reader, _writer) = tokio::io::duplex(16);
        let mut manager = DownloadManager::default();
        let mut events = manager.subscribe();
        let id = manager.start(reader, path.clone());
        assert!(manager.cancel(id));
        assert!(matches!(
            events.recv().await?,
            DownloadEvent::Cancelled { .. }
        ));
        assert!(!path.exists());
        Ok(())
    }
}
