//! HTTPS transport with per-recipe host allowlists and response limits.

use crate::{
    api::{ExtError, ExtResult, Page, recipe::RecipeManifest},
    recipe::{Documents, host_matches},
};
use async_trait::async_trait;
use futures_util::TryStreamExt;
use std::{sync::Arc, time::Duration};
use url::Url;

pub const DEFAULT_FETCH_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_FETCH_LIMIT: usize = 2 * 1024 * 1024;
pub const MAX_REDIRECTS: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawResponse {
    pub status: u16,
    pub location: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

/// A single request without redirect following. Transports may be mocked offline.
#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn get(&self, url: &str, max_bytes: usize) -> ExtResult<RawResponse>;
}

#[derive(Debug, Clone)]
pub struct HttpPolicy {
    pub timeout: Duration,
    pub max_bytes: usize,
    pub max_redirects: u8,
}

impl Default for HttpPolicy {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_FETCH_TIMEOUT,
            max_bytes: DEFAULT_FETCH_LIMIT,
            max_redirects: MAX_REDIRECTS,
        }
    }
}

/// HTTPS client enforcing an optional host allowlist on every redirect hop.
#[derive(Clone)]
pub struct HttpsClient {
    transport: Arc<dyn HttpTransport>,
    policy: HttpPolicy,
    hosts: Option<Arc<Vec<String>>>,
}

impl HttpsClient {
    /// Public HTTPS fetch (manifest add/update); no host allowlist.
    pub fn public(transport: Arc<dyn HttpTransport>, policy: HttpPolicy) -> Self {
        Self {
            transport,
            policy,
            hosts: None,
        }
    }

    /// Recipe fetch constrained to the manifest's `permissions.hosts`.
    pub fn allowlisted(
        transport: Arc<dyn HttpTransport>,
        policy: HttpPolicy,
        hosts: &[String],
    ) -> Self {
        Self {
            transport,
            policy,
            hosts: Some(Arc::new(hosts.to_vec())),
        }
    }

    pub async fn get_text(&self, start: &str) -> ExtResult<String> {
        let (_, content_type, body) = self.get_following(start).await?;
        if content_type
            .as_deref()
            .is_some_and(|value| value.to_ascii_lowercase().starts_with("video/"))
        {
            return Err(ExtError::Http("expected a text document".into()));
        }
        String::from_utf8(body).map_err(|_| ExtError::Http("response is not valid UTF-8".into()))
    }

    pub async fn get_page(&self, start: &str) -> ExtResult<Page> {
        let (url, content_type, body) = self.get_following(start).await?;
        let media_type = content_type
            .as_deref()
            .and_then(|value| value.split(';').next())
            .map(|value| value.trim().to_ascii_lowercase());
        let path = url.path().to_ascii_lowercase();
        let is_hls = media_type
            .as_deref()
            .is_some_and(|value| value.contains("mpegurl"))
            || path.ends_with(".m3u8");
        let is_media = !is_hls
            && media_type.as_deref().is_some_and(|value| {
                value.starts_with("video/")
                    || matches!(
                        value,
                        "application/octet-stream"
                            | "application/mp4"
                            | "application/vnd.apple.mpegurl"
                            | "application/x-mpegurl"
                    )
            })
            || (!is_hls
                && !media_type.as_deref().is_some_and(|value| {
                    matches!(value, "text/html" | "application/xhtml+xml" | "text/plain")
                })
                && path.ends_with(".mp4"));
        let body = if is_media {
            String::new()
        } else {
            String::from_utf8_lossy(&body).into_owned()
        };
        Ok(Page {
            url: url.to_string(),
            body,
            media_type,
            disposition: None,
            is_media,
            is_hls,
        })
    }

    async fn get_following(&self, start: &str) -> ExtResult<(Url, Option<String>, Vec<u8>)> {
        let mut url = allowed_url(start, self.hosts.as_ref().map(|hosts| hosts.as_slice()))?;
        let mut redirects = 0_u8;
        loop {
            let response = tokio::time::timeout(
                self.policy.timeout,
                self.transport.get(url.as_str(), self.policy.max_bytes),
            )
            .await
            .map_err(|_| {
                ExtError::Http(format!(
                    "request timed out: {}",
                    url.host_str().unwrap_or_default()
                ))
            })??;
            if response.body.len() > self.policy.max_bytes {
                return Err(ExtError::ResponseTooLarge(self.policy.max_bytes));
            }
            match response.status {
                200..=299 => return Ok((url, response.content_type, response.body)),
                301 | 302 | 303 | 307 | 308 => {
                    let location = response
                        .location
                        .ok_or_else(|| ExtError::Http("redirect without location".into()))?;
                    if redirects >= self.policy.max_redirects {
                        return Err(ExtError::TooManyRedirects(self.policy.max_redirects));
                    }
                    redirects += 1;
                    let next = url.join(&location).map_err(|error| {
                        ExtError::Http(format!("invalid redirect URL: {error}"))
                    })?;
                    url = allowed_url(
                        next.as_str(),
                        self.hosts.as_ref().map(|hosts| hosts.as_slice()),
                    )?;
                }
                status => {
                    return Err(ExtError::Http(format!("unexpected HTTP status {status}")));
                }
            }
        }
    }
}

fn allowed_url(value: &str, hosts: Option<&[String]>) -> ExtResult<Url> {
    let url = Url::parse(value).map_err(|error| ExtError::Http(format!("invalid URL: {error}")))?;
    if url.scheme() != "https" {
        return Err(ExtError::InsecureUrl(value.to_owned()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ExtError::Http("credentials in URL are not allowed".into()));
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err(ExtError::Http(
            "non-default HTTPS port is not allowed".into(),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| ExtError::Http("URL has no host".into()))?
        .to_ascii_lowercase();
    if let Some(hosts) = hosts
        && !hosts.iter().any(|pattern| host_matches(pattern, &host))
    {
        return Err(ExtError::BlockedHost(host));
    }
    Ok(url)
}

/// Real reqwest transport: rustls, no automatic redirects, streaming size cap.
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new() -> ExtResult<Self> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("OpenStream")
            .build()
            .map_err(|error| ExtError::Http(error.to_string()))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn get(&self, url: &str, max_bytes: usize) -> ExtResult<RawResponse> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| ExtError::Http(error.to_string()))?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            return Ok(RawResponse {
                status,
                location,
                content_type: None,
                body: Vec::new(),
            });
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream
            .try_next()
            .await
            .map_err(|error| ExtError::Http(error.to_string()))?
        {
            if body.len() + chunk.len() > max_bytes {
                return Err(ExtError::ResponseTooLarge(max_bytes));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(RawResponse {
            status,
            location,
            content_type,
            body,
        })
    }
}

/// Document source for one recipe, restricted to its declared hosts.
pub struct RecipeHttp {
    client: HttpsClient,
}

impl RecipeHttp {
    pub fn new(transport: Arc<dyn HttpTransport>, policy: HttpPolicy, hosts: &[String]) -> Self {
        Self {
            client: HttpsClient::allowlisted(transport, policy, hosts),
        }
    }
}

#[async_trait]
impl Documents for RecipeHttp {
    async fn fetch(&self, url: &str) -> ExtResult<String> {
        self.client.get_text(url).await
    }

    async fn fetch_page(&self, url: &str) -> ExtResult<Page> {
        self.client.get_page(url).await
    }
}

/// Creates per-recipe document sources bound to each manifest's allowlist.
pub trait DocumentsFactory: Send + Sync {
    fn for_recipe(&self, manifest: &RecipeManifest) -> Arc<dyn Documents>;
}

pub struct HttpDocumentsFactory {
    transport: Arc<dyn HttpTransport>,
    policy: HttpPolicy,
}

impl HttpDocumentsFactory {
    pub fn new(transport: Arc<dyn HttpTransport>, policy: HttpPolicy) -> Self {
        Self { transport, policy }
    }
}

impl DocumentsFactory for HttpDocumentsFactory {
    fn for_recipe(&self, manifest: &RecipeManifest) -> Arc<dyn Documents> {
        Arc::new(RecipeHttp::new(
            self.transport.clone(),
            self.policy.clone(),
            &manifest.permissions.hosts,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};

    type MockRoute = (u16, Option<String>, Vec<u8>);

    struct MockTransport {
        routes: Mutex<HashMap<String, MockRoute>>,
        delay: Option<Duration>,
    }

    impl MockTransport {
        fn new(routes: &[(&str, u16, Option<&str>, &str)]) -> Self {
            Self {
                routes: Mutex::new(
                    routes
                        .iter()
                        .map(|(url, status, location, body)| {
                            (
                                (*url).to_owned(),
                                (
                                    *status,
                                    location.map(str::to_owned),
                                    body.as_bytes().to_vec(),
                                ),
                            )
                        })
                        .collect(),
                ),
                delay: None,
            }
        }
    }

    #[async_trait]
    impl HttpTransport for MockTransport {
        async fn get(&self, url: &str, _max_bytes: usize) -> ExtResult<RawResponse> {
            if let Some(delay) = self.delay {
                tokio::time::sleep(delay).await;
            }
            self.routes
                .lock()
                .expect("routes")
                .get(url)
                .map(|(status, location, body)| RawResponse {
                    status: *status,
                    location: location.clone(),
                    content_type: None,
                    body: body.clone(),
                })
                .ok_or_else(|| ExtError::Http(format!("No mock route for {url}")))
        }
    }

    fn transport() -> Arc<MockTransport> {
        Arc::new(MockTransport::new(&[
            ("https://allowed.invalid/page", 200, None, "ok"),
            (
                "https://allowed.invalid/redirect",
                302,
                Some("https://allowed.invalid/page"),
                "",
            ),
            (
                "https://allowed.invalid/external",
                302,
                Some("https://other.invalid/page"),
                "",
            ),
            (
                "https://allowed.invalid/insecure",
                302,
                Some("http://allowed.invalid/page"),
                "",
            ),
            ("https://other.invalid/page", 200, None, "other"),
        ]))
    }

    fn hosts() -> Vec<String> {
        vec!["allowed.invalid".into()]
    }

    #[tokio::test]
    async fn allowlist_blocks_hosts_and_redirects() {
        let client = HttpsClient::allowlisted(transport(), HttpPolicy::default(), &hosts());
        assert_eq!(
            client
                .get_text("https://allowed.invalid/page")
                .await
                .expect("allowed"),
            "ok"
        );
        assert!(matches!(
            client.get_text("https://other.invalid/page").await,
            Err(ExtError::BlockedHost(host)) if host == "other.invalid"
        ));
        assert!(matches!(
            client.get_text("https://allowed.invalid/external").await,
            Err(ExtError::BlockedHost(host)) if host == "other.invalid"
        ));
        assert!(matches!(
            client.get_text("https://allowed.invalid/insecure").await,
            Err(ExtError::InsecureUrl(_))
        ));
        assert!(matches!(
            client.get_text("http://allowed.invalid/page").await,
            Err(ExtError::InsecureUrl(_))
        ));
    }

    #[tokio::test]
    async fn follows_allowed_redirects() -> ExtResult<()> {
        let client = HttpsClient::allowlisted(transport(), HttpPolicy::default(), &hosts());
        assert_eq!(
            client.get_text("https://allowed.invalid/redirect").await?,
            "ok"
        );
        Ok(())
    }

    #[tokio::test]
    async fn enforces_redirect_limit() -> ExtResult<()> {
        let mock = Arc::new(MockTransport::new(&[(
            "https://allowed.invalid/loop",
            302,
            Some("https://allowed.invalid/loop"),
            "",
        )]));
        let client = HttpsClient::allowlisted(mock, HttpPolicy::default(), &hosts());
        assert!(matches!(
            client.get_text("https://allowed.invalid/loop").await,
            Err(ExtError::TooManyRedirects(5))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn enforces_size_and_timeout_limits() -> ExtResult<()> {
        let mock = Arc::new(MockTransport::new(&[(
            "https://allowed.invalid/page",
            200,
            None,
            "0123456789",
        )]));
        let policy = HttpPolicy {
            max_bytes: 4,
            ..HttpPolicy::default()
        };
        let client = HttpsClient::allowlisted(mock.clone(), policy, &hosts());
        assert!(matches!(
            client.get_text("https://allowed.invalid/page").await,
            Err(ExtError::ResponseTooLarge(4))
        ));

        let mut slow = MockTransport::new(&[("https://allowed.invalid/page", 200, None, "ok")]);
        slow.delay = Some(Duration::from_millis(100));
        let policy = HttpPolicy {
            timeout: Duration::from_millis(10),
            ..HttpPolicy::default()
        };
        let client = HttpsClient::allowlisted(Arc::new(slow), policy, &hosts());
        assert!(matches!(
            client.get_text("https://allowed.invalid/page").await,
            Err(ExtError::Http(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn public_client_has_no_allowlist_but_requires_https() -> ExtResult<()> {
        let mock = transport();
        let client = HttpsClient::public(mock.clone(), HttpPolicy::default());
        assert_eq!(
            client.get_text("https://other.invalid/page").await?,
            "other"
        );
        assert!(matches!(
            client.get_text("http://other.invalid/page").await,
            Err(ExtError::InsecureUrl(_))
        ));
        assert!(matches!(
            client
                .get_text("https://user:pass@other.invalid/page")
                .await,
            Err(ExtError::Http(_))
        ));
        assert!(matches!(
            client.get_text("https://other.invalid:8443/page").await,
            Err(ExtError::Http(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn recipe_http_uses_manifest_hosts() -> Result<(), Box<dyn std::error::Error>> {
        let manifest: RecipeManifest = serde_json::from_str(
            r#"{"schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
                "id":"fixture","name":"Fixture","version":"1.0.0","description":"Test",
                "permissions":{"hosts":["allowed.invalid"]}}"#,
        )?;
        let factory = HttpDocumentsFactory::new(transport(), HttpPolicy::default());
        let documents = factory.for_recipe(&manifest);
        assert_eq!(documents.fetch("https://allowed.invalid/page").await?, "ok");
        assert!(matches!(
            documents.fetch("https://other.invalid/page").await,
            Err(ExtError::BlockedHost(_))
        ));
        Ok(())
    }
}
