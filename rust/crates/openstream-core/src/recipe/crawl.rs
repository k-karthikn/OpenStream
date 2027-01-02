use super::{Documents, ExtResult, Value, invalid};
use scraper::{Html, Selector};
use serde_json::json;

pub(super) async fn catalogue(
    start: &str,
    entry_selector: &str,
    link_selector: &str,
    next_selector: Option<&str>,
    max_pages: u32,
    max_items: u32,
    documents: &dyn Documents,
) -> ExtResult<Vec<Value>> {
    let mut url = url::Url::parse(start).map_err(invalid)?;
    let entry_selector = Selector::parse(entry_selector).map_err(|e| invalid(format!("{e:?}")))?;
    let link_selector = Selector::parse(link_selector).map_err(|e| invalid(format!("{e:?}")))?;
    let next_selector = next_selector
        .map(|s| Selector::parse(s).map_err(|e| invalid(format!("{e:?}"))))
        .transpose()?;
    let mut entries = Vec::new();
    let mut visited = std::collections::HashSet::new();
    for _ in 0..max_pages {
        if !visited.insert(url.to_string()) || entries.len() >= max_items as usize {
            break;
        }
        let html = Html::parse_document(&documents.fetch(url.as_str()).await?);
        for entry in html.select(&entry_selector) {
            if entries.len() >= max_items as usize {
                break;
            }
            if let Some(link) = entry.select(&link_selector).next()
                && let Some(href) = link.value().attr("href")
            {
                let target = url.join(href).map_err(invalid)?;
                entries.push(json!({"title": link.text().collect::<String>().trim(), "url": target.as_str()}));
            }
        }
        let next = next_selector
            .as_ref()
            .and_then(|selector| html.select(selector).next())
            .and_then(|element| element.value().attr("href"));
        let Some(next) = next else { break };
        url = url.join(next).map_err(invalid)?;
    }
    Ok(entries)
}
