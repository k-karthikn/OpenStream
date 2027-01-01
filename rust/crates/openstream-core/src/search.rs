//! Concurrent search with per-provider coverage and deterministic merging.

use crate::api::{ExtensionContext, SearchProvider, SearchResult};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc, time::Duration};
use tokio::task::JoinSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverageStatus {
    Ok,
    Timeout,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coverage {
    pub source: String,
    pub status: CoverageStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub coverage: Vec<Coverage>,
    pub truncated: bool,
}

pub struct SearchSource {
    pub id: String,
    pub provider: Arc<dyn SearchProvider>,
    pub context: ExtensionContext,
}

pub async fn search(
    sources: Vec<SearchSource>,
    query: &str,
    year: Option<u16>,
    limit: usize,
    timeout: Duration,
) -> SearchResponse {
    let mut tasks = JoinSet::new();
    for source in sources {
        let query = query.to_owned();
        tasks.spawn(async move {
            let outcome = tokio::time::timeout(
                timeout,
                source.provider.search(&source.context, &query, year),
            )
            .await;
            let (status, results) = match outcome {
                Ok(Ok(mut results)) => {
                    for result in &mut results {
                        result.source.clone_from(&source.id);
                    }
                    (CoverageStatus::Ok, results)
                }
                Ok(Err(error)) => (CoverageStatus::Error(error.to_string()), vec![]),
                Err(_) => (CoverageStatus::Timeout, vec![]),
            };
            (
                Coverage {
                    source: source.id,
                    status,
                },
                results,
            )
        });
    }
    let mut coverage = Vec::new();
    let mut results = Vec::new();
    while let Some(outcome) = tasks.join_next().await {
        match outcome {
            Ok((item, mut found)) => {
                coverage.push(item);
                results.append(&mut found);
            }
            Err(error) => coverage.push(Coverage {
                source: "task".into(),
                status: CoverageStatus::Error(error.to_string()),
            }),
        }
    }
    coverage.sort_by(|a, b| a.source.cmp(&b.source));
    results.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.url.cmp(&b.url))
    });
    let mut seen = HashSet::new();
    results.retain(|item| seen.insert(item.url.clone()));
    let truncated = results.len() > limit;
    results.truncate(limit);
    SearchResponse {
        results,
        coverage,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ExtError, SearchCapabilities, YearMode};
    use async_trait::async_trait;

    struct Fixture {
        score: f64,
        delay: bool,
        fail: bool,
    }

    #[async_trait]
    impl SearchProvider for Fixture {
        fn capabilities(&self) -> SearchCapabilities {
            SearchCapabilities {
                supports: true,
                year_mode: YearMode::None,
                aggregate: false,
            }
        }

        async fn search(
            &self,
            _: &ExtensionContext,
            _: &str,
            _: Option<u16>,
        ) -> crate::api::ExtResult<Vec<SearchResult>> {
            if self.delay {
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
            if self.fail {
                return Err(ExtError::NoResults);
            }
            Ok(vec![SearchResult {
                title: "Fixture".into(),
                url: "https://example.invalid/item".into(),
                source: "fixture".into(),
                referer: None,
                year: None,
                kind: None,
                score: self.score,
            }])
        }
    }

    fn source(id: &str, score: f64, delay: bool, fail: bool) -> SearchSource {
        SearchSource {
            id: id.into(),
            provider: Arc::new(Fixture { score, delay, fail }),
            context: ExtensionContext {
                settings: Default::default(),
                data_dir: Default::default(),
                cache_dir: Default::default(),
            },
        }
    }

    #[tokio::test]
    async fn merges_and_reports_coverage() {
        let response = search(
            vec![
                source("a", 1.0, false, false),
                source("b", 2.0, false, false),
                source("c", 0.0, true, false),
                source("d", 0.0, false, true),
            ],
            "fixture",
            None,
            10,
            Duration::from_millis(30),
        )
        .await;
        assert_eq!(response.results.len(), 1);
        assert_eq!(response.results[0].score, 2.0);
        assert_eq!(response.coverage[2].status, CoverageStatus::Timeout);
        assert!(matches!(
            response.coverage[3].status,
            CoverageStatus::Error(_)
        ));
        assert!(!response.truncated);
    }
}
