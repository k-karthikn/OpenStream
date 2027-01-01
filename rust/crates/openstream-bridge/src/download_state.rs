use crate::api::DownloadDto;
use openstream_core::download::DownloadManager;
use std::{
    collections::BTreeMap,
    sync::{Mutex, OnceLock},
};

#[derive(Default)]
pub(crate) struct Downloads {
    pub(crate) manager: DownloadManager,
    pub(crate) entries: BTreeMap<u64, DownloadDto>,
}

pub(crate) static DOWNLOADS: OnceLock<Mutex<Downloads>> = OnceLock::new();
