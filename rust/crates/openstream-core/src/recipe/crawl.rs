use super::{Documents, ExtResult, invalid};
use scraper::{Html, Selector};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use url::Url;

pub(super) struct CrawlRequest<'a> {
    pub start: &'a str,
    pub entry_selector: &'a str,
    pub link_selector: &'a str,
    pub next_selector: Option<&'a str>,
    pub max_pages: u32,
    pub max_items: u32,
    pub query: Option<&'a str>,
    pub junk: &'a [String],
    pub mode: &'a str,
}

pub(super) async fn catalogue(
    request: &CrawlRequest<'_>,
    documents: &dyn Documents,
) -> ExtResult<Vec<Value>> {
    let start = Url::parse(request.start).map_err(invalid)?;
    let host = start.host_str().map(str::to_ascii_lowercase);
    let entry_selector =
        Selector::parse(request.entry_selector).map_err(|e| invalid(format!("{e:?}")))?;
    let link_selector = if request.link_selector.trim().is_empty() {
        None
    } else {
        Some(Selector::parse(request.link_selector).map_err(|e| invalid(format!("{e:?}")))?)
    };
    let next_selector = request
        .next_selector
        .map(|selector| Selector::parse(selector).map_err(|e| invalid(format!("{e:?}"))))
        .transpose()?;
    let junk: HashSet<String> = request
        .junk
        .iter()
        .map(|title| casefold(title.trim()))
        .collect();
    let mut queue = VecDeque::from([start.clone()]);
    let mut visited: HashSet<String> = HashSet::new();
    let mut seen_entries: HashSet<String> = HashSet::new();
    let mut entries: Vec<Value> = Vec::new();
    let mut pages = 0_u32;

    while let Some(url) = queue.pop_front() {
        if pages >= request.max_pages || entries.len() >= request.max_items as usize {
            break;
        }
        let key = url.as_str().to_owned();
        if !visited.insert(key.clone()) {
            continue;
        }
        let body = match documents.fetch(&key).await {
            Ok(body) => body,
            Err(error) if pages == 0 => return Err(error),
            Err(_) => continue,
        };
        pages += 1;
        let html = Html::parse_document(&body);
        for entry in html.select(&entry_selector) {
            if entries.len() >= request.max_items as usize {
                break;
            }
            let link = match &link_selector {
                Some(selector) => entry
                    .select(selector)
                    .next()
                    .or_else(|| entry.value().attr("href").map(|_| entry)),
                None => Some(entry),
            };
            let Some(link) = link else { continue };
            let Some(href) = link.value().attr("href") else {
                continue;
            };
            let Ok(target) = url.join(href) else {
                continue;
            };
            if target.scheme() != "https" {
                continue;
            }
            let title = collapse(&link.text().collect::<String>());
            if !valid_title(&title, href, &junk) {
                continue;
            }
            let target = target.to_string();
            if !seen_entries.insert(target.clone()) {
                continue;
            }
            entries.push(json!({
                "title": title,
                "url": target,
                "referer": key,
            }));
        }
        if let Some(selector) = &next_selector {
            for anchor in html.select(selector) {
                let Some(href) = anchor.value().attr("href") else {
                    continue;
                };
                let Ok(target) = url.join(href) else { continue };
                if target.scheme() != "https" {
                    continue;
                }
                if let Some(host) = &host
                    && target.host_str().map(str::to_ascii_lowercase).as_ref() != Some(host)
                {
                    continue;
                }
                if !is_page_link(&anchor, href, &target) {
                    continue;
                }
                let next = target.to_string();
                if !visited.contains(&next) {
                    queue.push_back(target);
                }
            }
        }
    }
    if let Some(query) = request.query.filter(|query| !query.trim().is_empty()) {
        entries.retain(|entry| {
            entry
                .get("title")
                .and_then(Value::as_str)
                .is_some_and(|title| {
                    crate::matching::matches(
                        title.to_owned(),
                        Some(query.to_owned()),
                        request.mode.to_owned(),
                    )
                    .unwrap_or(false)
                })
        });
    }
    Ok(entries)
}

fn casefold(text: &str) -> String {
    use unicode_casefold::UnicodeCaseFold;
    text.case_fold().collect()
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn valid_title(title: &str, href: &str, junk: &HashSet<String>) -> bool {
    if title.is_empty() || href.is_empty() || href == "/" || href == "#" {
        return false;
    }
    let trimmed = title.trim();
    let single_or_number = trimmed.chars().count() == 1
        && trimmed.chars().all(|c| c.is_ascii_alphabetic())
        || trimmed.chars().all(|c| c.is_ascii_digit());
    if single_or_number {
        return false;
    }
    if junk.contains(&casefold(trimmed)) {
        return false;
    }
    !matches!(
        trimmed.to_ascii_lowercase().as_str(),
        "sms" | "facebook" | "twitter" | "whatsapp" | "share"
    )
}

fn is_page_link(anchor: &scraper::ElementRef<'_>, href: &str, target: &Url) -> bool {
    let title = collapse(&anchor.text().collect::<String>()).to_ascii_lowercase();
    let digit = !title.is_empty() && title.chars().all(|c| c.is_ascii_digit());
    let label = matches!(title.as_str(), "next" | "previous" | "prev" | "»" | "«");
    let rel = anchor.value().attr("rel").unwrap_or_default();
    let has_page = href.contains("page=") || target.query_pairs().any(|(key, _)| key == "page");
    digit || label || rel.split_whitespace().any(|part| part == "next") || has_page
}
