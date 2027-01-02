//! Structured HTML/JSON extraction and filtering helpers.

use super::{Documents, invalid, values::string};
use crate::api::{
    ExtResult,
    recipe::{FieldSpec, MAX_REGEX_LENGTH},
};
use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use url::Url;

pub(super) fn select_records(
    body: &str,
    group_selector: Option<&str>,
    group_fields: &BTreeMap<String, FieldSpec>,
    item_selector: Option<&str>,
    fields: &BTreeMap<String, FieldSpec>,
    output: &mut Vec<Value>,
) -> ExtResult<()> {
    let document = Html::parse_document(body);
    match group_selector {
        Some(selector) => {
            let groups = compile_selector(selector)?;
            let items = item_selector.map(compile_selector).transpose()?;
            for group in document.select(&groups) {
                let mut base = evaluate_fields(group, group_fields)?;
                match &items {
                    Some(item_selector) => {
                        for item in group.select(item_selector) {
                            let mut record = base.clone();
                            record.extend(evaluate_fields(item, fields)?);
                            output.push(Value::Object(record));
                        }
                    }
                    None => output.push(Value::Object(std::mem::take(&mut base))),
                }
            }
        }
        None => {
            let selector = item_selector.ok_or_else(|| {
                invalid("select_records requires a group_selector or item_selector")
            })?;
            let items = compile_selector(selector)?;
            for item in document.select(&items) {
                output.push(Value::Object(evaluate_fields(item, fields)?));
            }
        }
    }
    Ok(())
}

fn evaluate_fields(
    scope: ElementRef<'_>,
    fields: &BTreeMap<String, FieldSpec>,
) -> ExtResult<Map<String, Value>> {
    let mut record = Map::new();
    for (name, spec) in fields {
        record.insert(name.clone(), Value::String(extract_field(scope, spec)?));
    }
    Ok(record)
}

fn extract_field(scope: ElementRef<'_>, spec: &FieldSpec) -> ExtResult<String> {
    let element = if spec.selector.trim().is_empty() {
        Some(scope)
    } else {
        let selector = compile_selector(&spec.selector)?;
        scope.select(&selector).next()
    };
    let Some(element) = element else {
        return Ok(String::new());
    };
    let raw = match &spec.attribute {
        Some(attribute) => element
            .value()
            .attr(attribute)
            .unwrap_or_default()
            .to_owned(),
        None => {
            let excludes = spec
                .exclude
                .iter()
                .map(|selector| compile_selector(selector))
                .collect::<ExtResult<Vec<_>>>()?;
            let mut text = String::new();
            collect_text(*element, &excludes, &mut text);
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        }
    };
    match &spec.pattern {
        Some(pattern) => {
            if pattern.len() > MAX_REGEX_LENGTH {
                return Err(invalid(format!(
                    "Regex pattern exceeds {MAX_REGEX_LENGTH} bytes"
                )));
            }
            let regex = Regex::new(pattern).map_err(invalid)?;
            let group = spec.group.unwrap_or(1) as usize;
            Ok(regex
                .captures(&raw)
                .and_then(|captures| captures.get(group).or_else(|| captures.get(0)))
                .map(|matched| matched.as_str().to_owned())
                .unwrap_or_default())
        }
        None => Ok(raw),
    }
}

fn collect_text(node: ego_tree::NodeRef<'_, Node>, excludes: &[Selector], output: &mut String) {
    match node.value() {
        Node::Text(text) => {
            output.push_str(text);
            output.push(' ');
        }
        Node::Element(_) => {
            if let Some(element) = ElementRef::wrap(node)
                && excludes.iter().any(|selector| selector.matches(&element))
            {
                return;
            }
            for child in node.children() {
                collect_text(child, excludes, output);
            }
        }
        _ => {
            for child in node.children() {
                collect_text(child, excludes, output);
            }
        }
    }
}

pub(super) fn compile_selector(selector: &str) -> ExtResult<Selector> {
    Selector::parse(selector).map_err(|error| invalid(format!("Invalid selector: {error:?}")))
}

pub(super) fn filter_field(item: &Value, field: &str) -> Value {
    if field.is_empty() {
        item.clone()
    } else {
        item.get(field).cloned().unwrap_or(Value::Null)
    }
}

pub(super) fn predicate_holds(
    item: &Value,
    field: Option<&str>,
    predicate: &str,
    expected: &Value,
) -> ExtResult<bool> {
    let target = filter_field(item, field.unwrap_or_default());
    let result = match predicate {
        "equals" => values_equal(&target, expected),
        "not_equals" => !values_equal(&target, expected),
        "contains" => contains(&target, expected),
        "not_contains" => !contains(&target, expected),
        "in" => contains(expected, &target),
        "not_in" => !contains(expected, &target),
        "matches" => {
            let query = string(expected)?;
            let title = string(&target)?;
            crate::matching::matches(title, Some(query), "smart".into()).map_err(invalid)?
        }
        "matches_strict" => {
            let query = string(expected)?;
            let title = string(&target)?;
            crate::matching::matches(title, Some(query), "strict".into()).map_err(invalid)?
        }
        "regex" => {
            let pattern = string(expected)?;
            if pattern.len() > MAX_REGEX_LENGTH {
                return Err(invalid(format!(
                    "Regex pattern exceeds {MAX_REGEX_LENGTH} bytes"
                )));
            }
            let regex = Regex::new(&pattern).map_err(invalid)?;
            regex.is_match(&string(&target)?)
        }
        "path_equals" => match Url::parse(&string(&target)?) {
            Ok(url) => url.path() == string(expected)?,
            Err(_) => false,
        },
        "truthy" => super::values::truthy(&target),
        "empty" => !super::values::truthy(&target),
        other => return Err(invalid(format!("Unknown predicate: {other}"))),
    };
    Ok(result)
}

fn values_equal(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (Value::String(_) | Value::Number(_) | Value::Bool(_), _)
        | (_, Value::String(_) | Value::Number(_) | Value::Bool(_)) => {
            match (string(a), string(b)) {
                (Ok(left), Ok(right)) => left == right,
                _ => false,
            }
        }
        _ => false,
    }
}

fn contains(container: &Value, needle: &Value) -> bool {
    match container {
        Value::Array(values) => values.iter().any(|value| values_equal(value, needle)),
        Value::Object(map) => map
            .get(&string(needle).unwrap_or_default())
            .is_some_and(|value| !matches!(value, Value::Null)),
        other => {
            string(other)
                .ok()
                .zip(needle.as_str())
                .is_some_and(|(text, part)| text.contains(part))
                || string(other)
                    .ok()
                    .zip(string(needle).ok())
                    .is_some_and(|(text, part)| text.contains(&part))
        }
    }
}

pub(super) fn sort_values(list: &mut [Value], key: &str, descending: bool) {
    list.sort_by(|a, b| compare_items(a, b, key));
    if descending {
        list.reverse();
    }
}

fn compare_items(a: &Value, b: &Value, key: &str) -> std::cmp::Ordering {
    let left = filter_field(a, key);
    let right = filter_field(b, key);
    compare_values(&left, &right)
}

fn compare_values(left: &Value, right: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a
            .as_f64()
            .unwrap_or_default()
            .total_cmp(&b.as_f64().unwrap_or_default()),
        (Value::Number(a), Value::String(b)) => match b.parse::<f64>() {
            Ok(parsed) => a.as_f64().unwrap_or_default().total_cmp(&parsed),
            Err(_) => Ordering::Greater,
        },
        (Value::String(a), Value::Number(b)) => match a.parse::<f64>() {
            Ok(parsed) => parsed.total_cmp(&b.as_f64().unwrap_or_default()),
            Err(_) => Ordering::Less,
        },
        (Value::String(a), Value::String(b)) => a.cmp(b),
        (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
        (Value::Null, Value::Null) => Ordering::Equal,
        (Value::Null, _) => Ordering::Less,
        (_, Value::Null) => Ordering::Greater,
        _ => left.to_string().cmp(&right.to_string()),
    }
}

/// Evaluate a limited JSON path with `*` wildcard support.
pub(super) fn json_path(root: &Value, path: &str) -> Vec<Value> {
    let path = path.trim();
    if path.is_empty() || path == "$" {
        return super::values::items(root);
    }
    let path = path
        .strip_prefix("$.")
        .or_else(|| path.strip_prefix('$'))
        .unwrap_or(path);
    let segments: Vec<&str> = path
        .split('.')
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut nodes = vec![root.clone()];
    for segment in segments {
        let mut next = Vec::new();
        for node in nodes {
            if segment == "*" {
                match node {
                    Value::Array(values) => next.extend(values),
                    Value::Object(map) => next.extend(map.into_values()),
                    _ => {}
                }
            } else if let Some(key) = segment.strip_suffix("[]") {
                if let Some(value) = node.get(key) {
                    match value {
                        Value::Array(values) => next.extend(values.clone()),
                        other => next.push(other.clone()),
                    }
                }
            } else if segment == "[]" {
                if let Value::Array(values) = node {
                    next.extend(values);
                }
            } else if let Some(value) = node
                .get(segment)
                .or_else(|| segment.parse::<usize>().ok().and_then(|i| node.get(i)))
            {
                next.push(value.clone());
            }
        }
        nodes = next;
    }
    let mut found = Vec::new();
    for node in nodes {
        found.extend(super::values::items(&node));
    }
    found
}

pub(super) fn map_field<F>(value: &Value, field: Option<&str>, f: F) -> ExtResult<Value>
where
    F: Fn(&Value) -> ExtResult<Value> + Copy,
{
    match field {
        None | Some("") => super::values::map_shape(value, f),
        Some(field) => {
            let replace = |item: &Value| -> ExtResult<Value> {
                match item {
                    Value::Object(map) => {
                        let mut map = map.clone();
                        let current = map.get(field).cloned().unwrap_or(Value::Null);
                        map.insert(field.to_owned(), f(&current)?);
                        Ok(Value::Object(map))
                    }
                    other => f(other),
                }
            };
            match value {
                Value::Array(list) => list
                    .iter()
                    .map(replace)
                    .collect::<ExtResult<Vec<_>>>()
                    .map(Value::Array),
                other => replace(other),
            }
        }
    }
}

pub(super) fn lookup(
    value: &Value,
    field: &str,
    map: &BTreeMap<String, Value>,
    default: Option<&Value>,
) -> ExtResult<Value> {
    let lookup_one = |value: &Value| -> ExtResult<Value> {
        let key = string(value)?;
        Ok(map
            .get(&key)
            .or(default)
            .cloned()
            .unwrap_or_else(|| value.clone()))
    };
    map_field(value, Some(field), lookup_one)
}

pub(super) fn html_unescape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, entity)) = rest.split_once('&') {
        output.push_str(before);
        let Some(end) = entity.find(';') else {
            output.push('&');
            rest = entity;
            continue;
        };
        let name = &entity[..end];
        let decoded = match name {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" | "#39" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            _ if name.starts_with("#x") || name.starts_with("#X") => {
                u32::from_str_radix(&name[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if name.starts_with('#') => name[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(ch) = decoded {
            output.push(ch);
            rest = &entity[end + 1..];
        } else {
            output.push('&');
            rest = entity;
        }
    }
    output.push_str(rest);
    output
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn anchor_links(
    page_url: &str,
    html: &str,
    selectors: &[&str],
    junk: &[String],
    watch_pattern: Option<&str>,
) -> ExtResult<Vec<(String, String)>> {
    let document = Html::parse_document(html);
    let base = Url::parse(page_url).map_err(invalid)?;
    let junk: HashSet<String> = junk.iter().map(|item| item.trim().to_lowercase()).collect();
    let watch = watch_pattern.map(Regex::new).transpose().map_err(invalid)?;
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    for source in selectors {
        if source.trim().is_empty() {
            continue;
        }
        let selector = compile_selector(source)?;
        let mut any = false;
        for anchor in document.select(&selector) {
            let Some(href) = anchor.value().attr("href") else {
                continue;
            };
            let title = collapse(&anchor.text().collect::<String>());
            if title.is_empty()
                || href.trim().is_empty()
                || href.starts_with('#')
                || href.to_ascii_lowercase().starts_with("javascript:")
            {
                continue;
            }
            if junk.contains(&title.to_lowercase()) {
                continue;
            }
            if watch.as_ref().is_some_and(|regex| regex.is_match(&title)) {
                continue;
            }
            let Ok(target) = base.join(&html_unescape(href)) else {
                continue;
            };
            if target.scheme() != "https" {
                continue;
            }
            let target = target.to_string();
            if seen.insert(target.clone()) {
                found.push((title, target));
                any = true;
            }
        }
        if any {
            break;
        }
    }
    Ok(found)
}

pub(super) struct ResolveChainRequest<'a> {
    pub start_url: &'a str,
    pub title: &'a str,
    pub start_referer: &'a str,
    pub downloads: &'a str,
    pub entries: &'a str,
    pub generic: &'a str,
    pub junk: &'a [String],
    pub watch_pattern: Option<&'a str>,
    pub max_hops: u32,
}

pub(super) async fn resolve_chain(
    documents: &dyn Documents,
    request: ResolveChainRequest<'_>,
) -> ExtResult<Value> {
    let ResolveChainRequest {
        start_url,
        title,
        start_referer,
        downloads,
        entries,
        generic,
        junk,
        watch_pattern,
        max_hops,
    } = request;
    let mut url = start_url.to_owned();
    let mut referer = start_referer.to_owned();
    let mut visited = HashSet::new();
    for _ in 0..max_hops.max(1) {
        if !visited.insert(url.clone()) {
            return Err(invalid("download links form a loop"));
        }
        let page = documents.fetch_page(&url).await?;
        if page.is_hls {
            return Err(invalid("HLS streaming is not supported for downloads"));
        }
        if page.is_media {
            return Ok(json!({
                "url": page.url,
                "title": title,
                "referer": referer,
                "kind": "media",
            }));
        }
        let links = anchor_links(
            &page.url,
            &page.body,
            &[downloads, entries, generic],
            junk,
            watch_pattern,
        )?;
        let Some((link_title, next)) = links.first() else {
            return Err(invalid(format!(
                "no download or media links found at {}",
                page.url
            )));
        };
        let _ = link_title;
        referer = page.url.clone();
        url = next.clone();
    }
    Err(invalid("too many resolution steps"))
}
