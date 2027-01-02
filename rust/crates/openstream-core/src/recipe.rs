//! Declarative transformations over documents supplied by a caller.

use crate::api::{
    ChoiceOption, ChoicePrompt, ExtError, ExtResult, FlowOutcome, MediaRequest, Page, SearchResult,
    recipe::{
        DecodeStyle, InputRule, MAX_CRAWL_PAGES, MAX_ITEMS, MAX_REGEX_LENGTH, RecipeCondition,
        RecipeStep,
    },
};
use async_trait::async_trait;
use regex::Regex;
use scraper::{Html, Selector};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

mod crawl;
mod extract;
mod manifest;
mod provider;
mod values;

pub use manifest::{
    ManifestCompatibilityError, host_matches, load_manifest, valid_host, validate_compatibility,
    validate_manifest,
};
pub use provider::RecipeExtension;

const MAX_IF_DEPTH: usize = 16;

/// Document access is supplied by the caller, allowing offline fixture execution.
#[async_trait]
pub trait Documents: Send + Sync {
    async fn fetch(&self, url: &str) -> ExtResult<String>;

    /// Fetch with page metadata for generic resolution. Defaults wrap `fetch`.
    async fn fetch_page(&self, url: &str) -> ExtResult<Page> {
        let body = self.fetch(url).await?;
        Ok(Page {
            url: url.to_owned(),
            body,
            media_type: None,
            disposition: None,
            is_media: false,
            is_hls: false,
        })
    }
}

#[derive(Debug, Default)]
pub struct RecipeOutput {
    pub results: Vec<SearchResult>,
    pub flow: Option<FlowOutcome>,
}

pub async fn execute(
    steps: &[RecipeStep],
    mut values: BTreeMap<String, Value>,
    documents: &dyn Documents,
) -> ExtResult<RecipeOutput> {
    let mut result = RecipeOutput::default();
    run_steps(steps, &[], &mut values, documents, &mut result, 0).await?;
    Ok(result)
}

async fn run_steps(
    steps: &[RecipeStep],
    tail: &[RecipeStep],
    values: &mut BTreeMap<String, Value>,
    documents: &dyn Documents,
    result: &mut RecipeOutput,
    depth: usize,
) -> ExtResult<()> {
    for (step_index, step) in steps.iter().enumerate() {
        if result.flow.is_some() {
            return Ok(());
        }
        match step {
            RecipeStep::Url { template, output } | RecipeStep::Format { template, output } => {
                let rendered = values::render(template, values, 0)?;
                values.insert(output.clone(), Value::String(rendered));
            }
            RecipeStep::Validate {
                input,
                rule,
                message,
            } => {
                let text = values::string(values::get(values, input)?)?;
                let valid = match rule {
                    InputRule::NonEmpty => !text.trim().is_empty(),
                    InputRule::FourDigitYear => {
                        text.len() == 4 && text.bytes().all(|c| c.is_ascii_digit())
                    }
                    InputRule::ReleaseYear => {
                        text.len() == 4
                            && (text.starts_with("19") || text.starts_with("20"))
                            && text.bytes().all(|c| c.is_ascii_digit())
                    }
                    InputRule::AlphabeticFirstLetter => {
                        text.chars().next().is_some_and(char::is_alphabetic)
                    }
                    InputRule::AsciiFirstLetter => {
                        text.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                    }
                };
                if !valid {
                    return Err(invalid(
                        message
                            .clone()
                            .unwrap_or_else(|| format!("Invalid input: {input}")),
                    ));
                }
            }
            RecipeStep::Fetch {
                input,
                format,
                output,
            } => {
                let url = values::string(values::get(values, input)?)?;
                let body = documents.fetch(&url).await?;
                let value = match format {
                    crate::api::recipe::FetchFormat::Html => Value::String(body),
                    crate::api::recipe::FetchFormat::Json => {
                        serde_json::from_str(&body).map_err(invalid)?
                    }
                };
                values.insert(output.clone(), value);
            }
            RecipeStep::Select {
                input,
                selector,
                attribute,
                output,
            } => {
                let selector = Selector::parse(selector).map_err(|e| invalid(format!("{e:?}")))?;
                let mut selected = Vec::new();
                for body in values::items(values::get(values, input)?) {
                    let html = Html::parse_document(&values::string(&body)?);
                    for element in html.select(&selector) {
                        let text = match attribute {
                            Some(name) => element.value().attr(name).map(str::to_owned),
                            None => Some(element.text().collect::<String>().trim().to_owned()),
                        };
                        if let Some(text) = text {
                            selected.push(Value::String(text));
                        }
                    }
                }
                values.insert(output.clone(), Value::Array(selected));
            }
            RecipeStep::SelectRecords {
                input,
                group_selector,
                group_fields,
                item_selector,
                fields,
                output,
            } => {
                let mut records = Vec::new();
                for body in values::items(values::get(values, input)?) {
                    let body = values::string(&body)?;
                    extract::select_records(
                        &body,
                        group_selector.as_deref(),
                        group_fields,
                        item_selector.as_deref(),
                        fields,
                        &mut records,
                    )?;
                }
                values.insert(output.clone(), Value::Array(records));
            }
            RecipeStep::Capture {
                input,
                pattern,
                output,
            } => {
                if pattern.len() > MAX_REGEX_LENGTH {
                    return Err(invalid(format!(
                        "Regex pattern exceeds {MAX_REGEX_LENGTH} bytes"
                    )));
                }
                let regex = Regex::new(pattern).map_err(invalid)?;
                let mut captures = Vec::new();
                for value in values::items(values::get(values, input)?) {
                    for capture in regex.captures_iter(&values::string(&value)?) {
                        if let Some(group) = capture.get(1).or_else(|| capture.get(0)) {
                            captures.push(Value::String(group.as_str().to_owned()));
                        }
                    }
                }
                values.insert(output.clone(), Value::Array(captures));
            }
            RecipeStep::ParseJson { input, output } => {
                let parsed = values::items(values::get(values, input)?)
                    .into_iter()
                    .map(|value| serde_json::from_str(&values::string(&value)?).map_err(invalid))
                    .collect::<ExtResult<Vec<Value>>>()?;
                values.insert(output.clone(), Value::Array(parsed));
            }
            RecipeStep::JsonPath {
                input,
                path,
                output,
            } => {
                let mut found = Vec::new();
                for value in values::items(values::get(values, input)?) {
                    found.extend(extract::json_path(&value, path));
                }
                values.insert(output.clone(), Value::Array(found));
            }
            RecipeStep::Flatten { input, output } => {
                let mut flattened = Vec::new();
                for value in values::items(values::get(values, input)?) {
                    match value {
                        Value::Array(list) => flattened.extend(list),
                        other => flattened.push(other),
                    }
                }
                values.insert(output.clone(), Value::Array(flattened));
            }
            RecipeStep::Record { fields, output } => {
                let mut count = 1;
                for template in fields.values() {
                    let mut rest = template.as_str();
                    while let Some((_, after)) = rest.split_once('{') {
                        let (key, tail) = after
                            .split_once('}')
                            .ok_or_else(|| invalid("Unclosed template field"))?;
                        if let Some(list) = values::get(values, key)?.as_array() {
                            count = count.max(list.len());
                        }
                        rest = tail;
                    }
                }
                let mut records = Vec::new();
                for index in 0..count {
                    let mut record = Map::new();
                    for (key, template) in fields {
                        let text = values::render(template, values, index)?;
                        let value = if matches!(key.as_str(), "score" | "year") {
                            serde_json::from_str(&text).map_err(invalid)?
                        } else {
                            Value::String(text)
                        };
                        record.insert(key.clone(), value);
                    }
                    records.push(Value::Object(record));
                }
                values.insert(output.clone(), Value::Array(records));
            }
            RecipeStep::Map {
                input,
                fields,
                output,
            } => {
                let mut records = Vec::new();
                for item in values::items(values::get(values, input)?) {
                    let mut context = values.clone();
                    match &item {
                        Value::Object(map) => {
                            for (key, value) in map {
                                context.insert(key.clone(), value.clone());
                            }
                        }
                        other => {
                            context.insert("value".into(), other.clone());
                        }
                    }
                    let mut record = Map::new();
                    for (key, template) in fields {
                        record.insert(key.clone(), values::render_value(template, &context)?);
                    }
                    records.push(Value::Object(record));
                }
                values.insert(output.clone(), Value::Array(records));
            }
            RecipeStep::Limit {
                input,
                count,
                output,
            } => {
                let mut list = values::items(values::get(values, input)?);
                list.truncate((*count).min(MAX_ITEMS) as usize);
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Sort {
                input,
                key,
                descending,
                output,
            } => {
                let mut list = values::items(values::get(values, input)?);
                extract::sort_values(&mut list, key, *descending);
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Dedupe { input, key, output } => {
                let mut seen = std::collections::HashSet::new();
                let list = values::items(values::get(values, input)?)
                    .into_iter()
                    .filter(|v| {
                        seen.insert(
                            v.get(key)
                                .map(Value::to_string)
                                .unwrap_or_else(|| v.to_string()),
                        )
                    })
                    .collect();
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Group { input, key, output } => {
                let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                for value in values::items(values::get(values, input)?) {
                    let key = value
                        .get(key)
                        .map(values::string)
                        .transpose()?
                        .unwrap_or_default();
                    groups.entry(key).or_default().push(value);
                }
                values.insert(
                    output.clone(),
                    serde_json::to_value(groups).map_err(invalid)?,
                );
            }
            RecipeStep::Filter {
                input,
                field,
                predicate,
                value,
                output,
            } => {
                let expected = values::resolve_template(value, values)?;
                let list = values::items(values::get(values, input)?)
                    .into_iter()
                    .map(|item| {
                        extract::predicate_holds(&item, field.as_deref(), predicate, &expected)
                            .map(|keep| (item, keep))
                    })
                    .collect::<ExtResult<Vec<_>>>()?
                    .into_iter()
                    .filter_map(|(item, keep)| keep.then_some(item))
                    .collect();
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Spread { input } => {
                let value = values::get(values, input)?.clone();
                match value {
                    Value::Object(map) => {
                        for (key, value) in map {
                            if key != "values" && key != "steps" {
                                values.insert(key, value);
                            }
                        }
                    }
                    Value::Array(list) => {
                        if let Some(Value::Object(map)) = list.first() {
                            for (key, value) in map {
                                if key != "values" && key != "steps" {
                                    values.insert(key.clone(), value.clone());
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            RecipeStep::Pluck {
                input,
                field,
                output,
            } => {
                let list = values::items(values::get(values, input)?)
                    .into_iter()
                    .map(|item| match &item {
                        Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
                        _ if field.is_empty() => item,
                        _ => Value::Null,
                    })
                    .collect();
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Get {
                input,
                path,
                default,
                output,
            } => {
                let value = values::get(values, input)?;
                let selected = values::get_path(value, path)
                    .cloned()
                    .or_else(|| default.as_deref().cloned())
                    .unwrap_or(Value::Null);
                values.insert(output.clone(), selected);
            }
            RecipeStep::Render { input, output } => {
                let template = values::string(values::get(values, input)?)?;
                let rendered = values::render(&template, values, 0)?;
                values.insert(output.clone(), Value::String(rendered));
            }
            RecipeStep::Fail { message } => {
                return Err(ExtError::Scrape(message.clone()));
            }
            RecipeStep::Lookup {
                input,
                field,
                map,
                default,
                output,
            } => {
                let mapped = extract::lookup(
                    values::get(values, input)?,
                    field.as_deref().unwrap_or_default(),
                    map,
                    default.as_deref(),
                )?;
                values.insert(output.clone(), mapped);
            }
            RecipeStep::JoinUrl {
                base,
                input,
                output,
            } => {
                let base = values::string(values::get(values, base)?)?;
                let base = url::Url::parse(&base).map_err(invalid)?;
                let joined = values::map_shape(values::get(values, input)?, |value| {
                    let path = values::string(value)?;
                    let joined = base.join(&path).map_err(invalid)?;
                    Ok(Value::String(joined.to_string()))
                })?;
                values.insert(output.clone(), joined);
            }
            RecipeStep::Slice {
                input,
                start,
                end,
                output,
            } => {
                let list = values::items(values::get(values, input)?);
                let end = end.unwrap_or(list.len()).min(list.len());
                let start = (*start).min(end);
                values.insert(output.clone(), Value::Array(list[start..end].to_vec()));
            }
            RecipeStep::Take {
                input,
                index,
                output,
            } => {
                let value = values::get(values, input)?;
                let selected = match value {
                    Value::Array(list) => list.get(*index).cloned().unwrap_or(Value::Null),
                    Value::String(text) => text
                        .chars()
                        .nth(*index)
                        .map(|ch| Value::String(ch.to_string()))
                        .unwrap_or(Value::Null),
                    other => {
                        if *index == 0 {
                            other.clone()
                        } else {
                            Value::Null
                        }
                    }
                };
                values.insert(output.clone(), selected);
            }
            RecipeStep::ResolveChain {
                url,
                title,
                referer,
                downloads,
                entries,
                generic_links,
                junk,
                watch_pattern,
                max_hops,
                output,
            } => {
                let url_value = values::string(values::get(values, url)?)?;
                let title_value = values::string(values::get(values, title)?)?;
                let referer_value = match referer {
                    Some(name) => values::string(values::get(values, name)?)?,
                    None => String::new(),
                };
                let junk_text: Vec<String> = match junk {
                    Some(name) => match values::get(values, name)? {
                        Value::Array(list) => list
                            .iter()
                            .map(values::string)
                            .collect::<ExtResult<Vec<_>>>()?,
                        Value::String(text) => vec![text.clone()],
                        _ => Vec::new(),
                    },
                    None => Vec::new(),
                };
                let resolved = extract::resolve_chain(
                    documents,
                    extract::ResolveChainRequest {
                        start_url: &url_value,
                        title: &title_value,
                        start_referer: &referer_value,
                        downloads,
                        entries,
                        generic: generic_links,
                        junk: &junk_text,
                        watch_pattern: watch_pattern.as_deref(),
                        max_hops: (*max_hops).min(25),
                    },
                )
                .await?;
                values.insert(output.clone(), resolved);
            }
            RecipeStep::EmitResults { input } => {
                result.results.extend(
                    values::items(values::get(values, input)?)
                        .into_iter()
                        .map(|value| serde_json::from_value(value).map_err(invalid))
                        .collect::<ExtResult<Vec<SearchResult>>>()?,
                );
            }
            RecipeStep::EmitMedia { input, kind } => {
                let mut value = match values::get(values, input)? {
                    Value::Array(items) if items.len() == 1 => items[0].clone(),
                    Value::Array(_) => return Err(invalid("Select one media request first")),
                    value => value.clone(),
                };
                if let Some(object) = value.as_object_mut() {
                    object.insert("kind".into(), serde_json::to_value(kind).map_err(invalid)?);
                }
                let request: MediaRequest = serde_json::from_value(value).map_err(invalid)?;
                result.flow = Some(FlowOutcome::Ready { request });
            }
            RecipeStep::Choices {
                input,
                label,
                title,
            } => {
                let entries = values::items(values::get(values, input)?);
                let options = entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| {
                        let text = entry
                            .get(label)
                            .map(values::string)
                            .transpose()?
                            .unwrap_or_else(|| index.to_string());
                        Ok(ChoiceOption {
                            id: index.to_string(),
                            label: text,
                        })
                    })
                    .collect::<ExtResult<Vec<_>>>()?;
                let mut remaining = steps[step_index + 1..].to_vec();
                remaining.extend_from_slice(tail);
                result.flow = Some(FlowOutcome::Choice {
                    prompt: ChoicePrompt {
                        title: title.clone().unwrap_or_else(|| label.clone()),
                        options,
                    },
                    continuation: json!({
                        "values": values, "steps": remaining,
                        "input": input, "entries": entries,
                    }),
                });
                return Ok(());
            }
            RecipeStep::Crawl {
                input,
                entry_selector,
                link_selector,
                next_selector,
                max_pages,
                max_items,
                query,
                junk,
                mode,
                output,
            } => {
                let start = values::string(values::get(values, input)?)?;
                let query_value = match query {
                    Some(name) => values::get(values, name)?.clone(),
                    None => Value::Null,
                };
                let query_text = match &query_value {
                    Value::String(text) => Some(text.clone()),
                    _ => None,
                };
                let junk_values: Vec<String> = match junk {
                    Some(name) => match values::get(values, name)? {
                        Value::Array(list) => list
                            .iter()
                            .map(values::string)
                            .collect::<ExtResult<Vec<_>>>()?,
                        Value::String(text) => vec![text.clone()],
                        _ => Vec::new(),
                    },
                    None => Vec::new(),
                };
                let mode = mode.clone().unwrap_or_else(|| "smart".to_owned());
                let request = crawl::CrawlRequest {
                    start: &start,
                    entry_selector,
                    link_selector,
                    next_selector: next_selector.as_deref(),
                    max_pages: (*max_pages).min(MAX_CRAWL_PAGES),
                    max_items: (*max_items).min(MAX_ITEMS),
                    query: query_text.as_deref(),
                    junk: &junk_values,
                    mode: &mode,
                };
                let entries = crawl::catalogue(&request, documents).await?;
                values.insert(output.clone(), Value::Array(entries));
            }
            RecipeStep::Normalize {
                input,
                mode,
                output,
            } => {
                let mapped = values::map_shape(values::get(values, input)?, |value| {
                    let text = values::string(value)?;
                    Ok(Value::String(values::normalize(&text, *mode)))
                })?;
                values.insert(output.clone(), mapped);
            }
            RecipeStep::Encode {
                input,
                mode,
                output,
            } => {
                let mapped = values::map_shape(values::get(values, input)?, |value| {
                    let text = values::string(value)?;
                    Ok(Value::String(values::encode(&text, *mode)))
                })?;
                values.insert(output.clone(), mapped);
            }
            RecipeStep::DecodeEscapes {
                input,
                style,
                output,
            } => {
                let mapped = values::map_shape(values::get(values, input)?, |value| {
                    let text = values::string(value)?;
                    match style {
                        DecodeStyle::JsonString => {
                            let text = extract::html_unescape(&text);
                            let decoded: String =
                                serde_json::from_str(&format!("\"{text}\"")).map_err(invalid)?;
                            Ok(Value::String(decoded))
                        }
                    }
                })?;
                values.insert(output.clone(), mapped);
            }
            RecipeStep::ParseNumber {
                input,
                field,
                strip,
                default,
                output,
            } => {
                let parse = |value: &Value| -> ExtResult<Value> {
                    let parsed = match value {
                        Value::Number(number) => number.as_f64(),
                        Value::Null => None,
                        other => {
                            let mut text = values::string(other)?;
                            if let Some(strip) = strip {
                                for ch in strip.chars() {
                                    text = text.replace(ch, "");
                                }
                            }
                            text.trim().parse::<f64>().ok()
                        }
                    }
                    .or(*default)
                    .unwrap_or(0.0);
                    let number = if parsed.is_finite()
                        && parsed.fract() == 0.0
                        && parsed >= i64::MIN as f64
                        && parsed <= i64::MAX as f64
                    {
                        serde_json::Number::from(parsed as i64)
                    } else {
                        serde_json::Number::from_f64(parsed)
                            .ok_or_else(|| invalid("Non-finite number"))?
                    };
                    Ok(Value::Number(number))
                };
                let mapped =
                    extract::map_field(values::get(values, input)?, field.as_deref(), parse)?;
                values.insert(output.clone(), mapped);
            }
            RecipeStep::Set { value, output } => {
                values.insert(output.clone(), value.clone());
            }
            RecipeStep::If {
                condition,
                then_steps,
                else_steps,
            } => {
                if depth >= MAX_IF_DEPTH {
                    return Err(invalid("Nested if steps exceed the depth limit"));
                }
                let branch = if condition_holds(condition, values)? {
                    then_steps
                } else {
                    else_steps
                };
                let mut nested_tail = steps[step_index + 1..].to_vec();
                nested_tail.extend_from_slice(tail);
                Box::pin(run_steps(
                    branch,
                    &nested_tail,
                    values,
                    documents,
                    result,
                    depth + 1,
                ))
                .await?;
                if result.flow.is_some() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

fn condition_holds(
    condition: &RecipeCondition,
    values: &BTreeMap<String, Value>,
) -> ExtResult<bool> {
    match condition {
        RecipeCondition::Truthy { input } => Ok(values::truthy(values::get(values, input)?)),
        RecipeCondition::Empty { input } => Ok(!values::truthy(values::get(values, input)?)),
        RecipeCondition::Equals { input, value } => {
            extract::predicate_holds(values::get(values, input)?, None, "equals", value)
        }
        RecipeCondition::Contains { input, value } => {
            extract::predicate_holds(values::get(values, input)?, None, "contains", value)
        }
        RecipeCondition::Regex { input, pattern } => extract::predicate_holds(
            values::get(values, input)?,
            None,
            "regex",
            &Value::String(pattern.clone()),
        ),
        RecipeCondition::CountGreater { input, value } => {
            let count = match values::get(values, input)? {
                Value::Array(list) => list.len(),
                Value::Object(map) => map.len(),
                Value::String(text) => text.chars().count(),
                _ => 0,
            };
            Ok(count > *value)
        }
        RecipeCondition::All { conditions } => {
            for condition in conditions {
                if !condition_holds(condition, values)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        RecipeCondition::Any { conditions } => {
            for condition in conditions {
                if condition_holds(condition, values)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        RecipeCondition::Not { condition } => Ok(!condition_holds(condition, values)?),
    }
}

fn invalid(error: impl std::fmt::Display) -> ExtError {
    ExtError::InvalidRecipe(error.to_string())
}

/// Resume a choice returned by the recipe interpreter.
pub async fn resume(
    continuation: Value,
    choice_id: &str,
    documents: &dyn Documents,
) -> ExtResult<FlowOutcome> {
    let mut values: BTreeMap<String, Value> =
        serde_json::from_value(continuation["values"].clone()).map_err(invalid)?;
    let steps: Vec<RecipeStep> =
        serde_json::from_value(continuation["steps"].clone()).map_err(invalid)?;
    let input = continuation["input"]
        .as_str()
        .ok_or_else(|| invalid("Missing choice input"))?;
    let index: usize = choice_id.parse().map_err(invalid)?;
    let entry = continuation["entries"]
        .as_array()
        .and_then(|entries| entries.get(index))
        .ok_or_else(|| invalid("Unknown choice"))?
        .clone();
    values.insert(input.to_owned(), entry.clone());
    if let Value::Object(map) = entry {
        for (key, value) in map {
            values.insert(key, value);
        }
    }
    execute(&steps, values, documents)
        .await?
        .flow
        .ok_or_else(|| invalid("No flow outcome"))
}
