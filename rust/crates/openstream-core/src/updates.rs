//! App release information for the external update handoff.

use semver::Version;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub page: String,
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("could not fetch release information: {0}")]
    Http(#[from] reqwest::Error),
    #[error("invalid release information: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid release version: {0}")]
    Version(#[from] semver::Error),
}

#[derive(Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    body: Option<String>,
    html_url: String,
}

/// Parse the release service response and compare it with the installed version.
pub fn available_release(body: &str, installed: &Version) -> Result<Option<Release>, UpdateError> {
    let response: ReleaseResponse = serde_json::from_str(body)?;
    let version = Version::parse(response.tag_name.trim_start_matches('v'))?;
    Ok((version > *installed).then_some(Release {
        version,
        notes: response.body.unwrap_or_default(),
        page: response.html_url,
    }))
}

pub async fn check_release(
    feed: &str,
    installed: &Version,
) -> Result<Option<Release>, UpdateError> {
    let body = reqwest::Client::new()
        .get(feed)
        .timeout(std::time::Duration::from_secs(15))
        .header(reqwest::header::USER_AGENT, "OpenStream")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    available_release(&body, installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_release_versions() -> Result<(), UpdateError> {
        let body =
            r#"{"tag_name":"v0.2.0","body":"Notes","html_url":"https://example.invalid/release"}"#;
        let release = available_release(body, &Version::new(0, 1, 0))?;
        assert_eq!(release.map(|r| r.version), Some(Version::new(0, 2, 0)));
        assert!(available_release(body, &Version::new(0, 2, 0))?.is_none());
        assert!(available_release(body, &Version::new(0, 3, 0))?.is_none());
        Ok(())
    }
}
