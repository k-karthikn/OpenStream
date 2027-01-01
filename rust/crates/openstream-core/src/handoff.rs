//! Decisions for opening resolved media in external applications.

use crate::api::{MediaKind, MediaRequest};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffTarget {
    pub url: String,
    pub can_download: bool,
    pub headers_required: bool,
}

pub fn handoff(request: &MediaRequest) -> HandoffTarget {
    HandoffTarget {
        url: request.url.clone(),
        can_download: request.kind == MediaKind::Media,
        headers_required: request.referer.is_some() || !request.headers.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_and_stream_have_different_actions() {
        let mut request = MediaRequest {
            url: "https://example.invalid/file".into(),
            title: "Fixture".into(),
            referer: Some("https://example.invalid/".into()),
            kind: MediaKind::Media,
            fallbacks: vec![],
            headers: Default::default(),
            filename: None,
        };
        assert!(handoff(&request).can_download);
        assert!(handoff(&request).headers_required);
        request.kind = MediaKind::Magnet;
        assert!(!handoff(&request).can_download);
    }
}
