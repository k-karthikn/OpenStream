//! Shared value helpers for the recipe interpreter.

use super::invalid;
use crate::api::{ExtResult, recipe::NormalizeMode};
use serde_json::Value;
use std::collections::BTreeMap;
use unicode_casefold::UnicodeCaseFold;

pub(super) fn get<'a>(values: &'a BTreeMap<String, Value>, key: &str) -> ExtResult<&'a Value> {
    values
        .get(key)
        .ok_or_else(|| invalid(format!("Unknown value: {key}")))
}

pub(super) fn string(value: &Value) -> ExtResult<String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(_) | Value::Bool(_) => Ok(value.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(invalid("Expected a scalar value")),
    }
}

pub(super) fn items(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(values) => values.clone(),
        _ => vec![value.clone()],
    }
}

pub(super) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|value| value != 0.0),
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(values) => !values.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Map a scalar-or-array value while preserving its shape.
pub(super) fn map_shape<F>(value: &Value, f: F) -> ExtResult<Value>
where
    F: Fn(&Value) -> ExtResult<Value>,
{
    match value {
        Value::Array(values) => {
            let mapped = values.iter().map(&f).collect::<ExtResult<Vec<Value>>>()?;
            Ok(Value::Array(mapped))
        }
        other => f(other),
    }
}

pub(super) fn normalize(text: &str, mode: NormalizeMode) -> String {
    match mode {
        NormalizeMode::Whitespace => {
            let folded: String = text.case_fold().collect();
            folded.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        NormalizeMode::Words => {
            crate::matching::normalize_text(text.to_owned()).unwrap_or_default()
        }
    }
}

pub(super) fn encode(text: &str, mode: crate::api::recipe::EncodeMode) -> String {
    use crate::api::recipe::EncodeMode;
    let mut output = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        let ch = *byte as char;
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            output.push(ch);
        } else if *byte == b' ' && mode == EncodeMode::QueryPlus {
            output.push('+');
        } else {
            output.push_str(&format!("%{byte:02X}"));
        }
    }
    output
}

pub(super) fn render(
    template: &str,
    values: &BTreeMap<String, Value>,
    index: usize,
) -> ExtResult<String> {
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

/// Render a template for one item; an exact single placeholder keeps JSON types.
pub(super) fn render_value(template: &str, context: &BTreeMap<String, Value>) -> ExtResult<Value> {
    if let Some(key) = exact_placeholder(template) {
        return Ok(get(context, key)?.clone());
    }
    Ok(Value::String(render(template, context, 0)?))
}

pub(super) fn resolve_template(
    value: &Value,
    values: &BTreeMap<String, Value>,
) -> ExtResult<Value> {
    match value {
        Value::String(text) if text.contains('{') => render_value(text, values),
        other => Ok(other.clone()),
    }
}

pub(super) fn exact_placeholder(template: &str) -> Option<&str> {
    let inner = template.strip_prefix('{')?.strip_suffix('}')?;
    if inner.contains('{') || inner.contains('}') {
        None
    } else {
        Some(inner)
    }
}

pub(super) fn get_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for segment in path.split('.') {
        current = current.get(segment)?;
    }
    Some(current)
}
