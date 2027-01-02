//! Declarative transformations over documents supplied by a caller.

use crate::api::{
    ChoiceOption, ChoicePrompt, ExtError, ExtResult, FlowOutcome, MediaRequest, SearchResult,
    recipe::{InputRule, MAX_CRAWL_PAGES, MAX_ITEMS, MAX_REGEX_LENGTH, RecipeStep},
};
use async_trait::async_trait;
use regex::Regex;
use scraper::{Html, Selector};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

mod crawl;
mod manifest;
mod provider;

pub use manifest::{
    ManifestCompatibilityError, host_matches, load_manifest, valid_host, validate_compatibility,
    validate_manifest,
};
pub use provider::RecipeExtension;

/// Document access is supplied by the caller, allowing offline fixture execution.
#[async_trait]
pub trait Documents: Send + Sync {
    async fn fetch(&self, url: &str) -> ExtResult<String>;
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
    for (step_index, step) in steps.iter().enumerate() {
        match step {
            RecipeStep::Url { template, output } | RecipeStep::Format { template, output } => {
                values.insert(output.clone(), Value::String(render(template, &values, 0)?));
            }
            RecipeStep::Validate { input, rule } => {
                let text = string(get(&values, input)?)?;
                let valid = match rule {
                    InputRule::NonEmpty => !text.trim().is_empty(),
                    InputRule::FourDigitYear => {
                        text.len() == 4 && text.bytes().all(|c| c.is_ascii_digit())
                    }
                    InputRule::AlphabeticFirstLetter => {
                        text.chars().next().is_some_and(char::is_alphabetic)
                    }
                };
                if !valid {
                    return Err(invalid(format!("Invalid input: {input}")));
                }
            }
            RecipeStep::Fetch {
                input,
                format,
                output,
            } => {
                let url = string(get(&values, input)?)?;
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
                for body in items(get(&values, input)?) {
                    let html = Html::parse_document(&string(&body)?);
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
                for value in items(get(&values, input)?) {
                    for capture in regex.captures_iter(&string(&value)?) {
                        if let Some(group) = capture.get(1).or_else(|| capture.get(0)) {
                            captures.push(Value::String(group.as_str().to_owned()));
                        }
                    }
                }
                values.insert(output.clone(), Value::Array(captures));
            }
            RecipeStep::ParseJson { input, output } => {
                let parsed = items(get(&values, input)?)
                    .into_iter()
                    .map(|value| serde_json::from_str(&string(&value)?).map_err(invalid))
                    .collect::<ExtResult<Vec<Value>>>()?;
                values.insert(output.clone(), Value::Array(parsed));
            }
            RecipeStep::JsonPath {
                input,
                path,
                output,
            } => {
                let mut found = Vec::new();
                for value in items(get(&values, input)?) {
                    let mut current = Some(&value);
                    for segment in path
                        .trim_start_matches("$.")
                        .split('.')
                        .filter(|s| !s.is_empty())
                    {
                        current = current.and_then(|v| {
                            v.get(segment)
                                .or_else(|| segment.parse::<usize>().ok().and_then(|i| v.get(i)))
                        });
                    }
                    if let Some(value) = current {
                        found.extend(items(value));
                    }
                }
                values.insert(output.clone(), Value::Array(found));
            }
            RecipeStep::Record { fields, output } => {
                let mut count = 1;
                for template in fields.values() {
                    let mut rest = template.as_str();
                    while let Some((_, after)) = rest.split_once('{') {
                        let (key, tail) = after
                            .split_once('}')
                            .ok_or_else(|| invalid("Unclosed template field"))?;
                        if let Some(list) = get(&values, key)?.as_array() {
                            count = count.max(list.len());
                        }
                        rest = tail;
                    }
                }
                let mut records = Vec::new();
                for index in 0..count {
                    let mut record = Map::new();
                    for (key, template) in fields {
                        let text = render(template, &values, index)?;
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
            RecipeStep::Limit {
                input,
                count,
                output,
            } => {
                let mut list = items(get(&values, input)?);
                list.truncate((*count).min(MAX_ITEMS) as usize);
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Sort {
                input,
                key,
                descending,
                output,
            } => {
                let mut list = items(get(&values, input)?);
                list.sort_by_key(|v| v.get(key).map(Value::to_string).unwrap_or_default());
                if *descending {
                    list.reverse();
                }
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Dedupe { input, key, output } => {
                let mut seen = std::collections::HashSet::new();
                let list = items(get(&values, input)?)
                    .into_iter()
                    .filter(|v| seen.insert(v.get(key).unwrap_or(v).to_string()))
                    .collect();
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::Group { input, key, output } => {
                let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
                for value in items(get(&values, input)?) {
                    let key = value.get(key).map(string).transpose()?.unwrap_or_default();
                    groups.entry(key).or_default().push(value);
                }
                values.insert(
                    output.clone(),
                    serde_json::to_value(groups).map_err(invalid)?,
                );
            }
            RecipeStep::Filter {
                input,
                predicate,
                value,
                output,
            } => {
                let list = items(get(&values, input)?)
                    .into_iter()
                    .filter(|item| match predicate.as_str() {
                        "equals" => item == value,
                        "contains" => item
                            .as_str()
                            .zip(value.as_str())
                            .is_some_and(|(a, b)| a.contains(b)),
                        _ => false,
                    })
                    .collect();
                if !matches!(predicate.as_str(), "equals" | "contains") {
                    return Err(invalid(format!("Unknown predicate: {predicate}")));
                }
                values.insert(output.clone(), Value::Array(list));
            }
            RecipeStep::EmitResults { input } => {
                result.results.extend(
                    items(get(&values, input)?)
                        .into_iter()
                        .map(|value| serde_json::from_value(value).map_err(invalid))
                        .collect::<ExtResult<Vec<SearchResult>>>()?,
                );
            }
            RecipeStep::EmitMedia { input, kind } => {
                let mut value = match get(&values, input)? {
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
            RecipeStep::Choices { input, label } => {
                let entries = items(get(&values, input)?);
                let options = entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| {
                        let text = entry
                            .get(label)
                            .map(string)
                            .transpose()?
                            .unwrap_or_else(|| index.to_string());
                        Ok(ChoiceOption {
                            id: index.to_string(),
                            label: text,
                        })
                    })
                    .collect::<ExtResult<Vec<_>>>()?;
                result.flow = Some(FlowOutcome::Choice {
                    prompt: ChoicePrompt {
                        title: label.clone(),
                        options,
                    },
                    continuation: json!({
                        "values": values, "steps": &steps[step_index + 1..],
                        "input": input, "entries": entries,
                    }),
                });
                return Ok(result);
            }
            RecipeStep::Crawl {
                input,
                entry_selector,
                link_selector,
                next_selector,
                max_pages,
                max_items,
                output,
            } => {
                let entries = crawl::catalogue(
                    &string(get(&values, input)?)?,
                    entry_selector,
                    link_selector,
                    next_selector.as_deref(),
                    (*max_pages).min(MAX_CRAWL_PAGES),
                    (*max_items).min(MAX_ITEMS),
                    documents,
                )
                .await?;
                values.insert(output.clone(), Value::Array(entries));
            }
        }
    }
    Ok(result)
}

fn invalid(error: impl std::fmt::Display) -> ExtError {
    ExtError::InvalidRecipe(error.to_string())
}

fn get<'a>(values: &'a BTreeMap<String, Value>, key: &str) -> ExtResult<&'a Value> {
    values
        .get(key)
        .ok_or_else(|| invalid(format!("Unknown value: {key}")))
}

fn string(value: &Value) -> ExtResult<String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(_) | Value::Bool(_) => Ok(value.to_string()),
        _ => Err(invalid("Expected a scalar value")),
    }
}

fn items(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(values) => values.clone(),
        _ => vec![value.clone()],
    }
}

fn render(template: &str, values: &BTreeMap<String, Value>, index: usize) -> ExtResult<String> {
    let mut output = String::new();
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        output.push_str(before);
        let (key, tail) = after
            .split_once('}')
            .ok_or_else(|| invalid("Unclosed template field"))?;
        let value = get(values, key)?;
        let value = if let Value::Array(list) = value {
            list.get(index)
                .ok_or_else(|| invalid(format!("Missing item in {key}")))?
        } else {
            value
        };
        output.push_str(&string(value)?);
        rest = tail;
    }
    output.push_str(rest);
    Ok(output)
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
    values.insert(input.to_owned(), entry);
    execute(&steps, values, documents)
        .await?
        .flow
        .ok_or_else(|| invalid("No flow outcome"))
}
