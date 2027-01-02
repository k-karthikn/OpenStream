use async_trait::async_trait;
use openstream_core::{
    api::{
        ExtError, ExtResult, FlowOutcome, Page,
        recipe::{RecipeManifest, RecipeStep},
    },
    recipe::{Documents, execute},
};
use semver::Version;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct Fixture;

#[async_trait]
impl Documents for Fixture {
    async fn fetch(&self, url: &str) -> ExtResult<String> {
        match url {
            "https://example.invalid/?q=hello+world" => Ok(
                r#"<div x-data="{ servers: JSON.parse('[{\u0022n\u0022:\u0022One\u0022,\u0022t\u0022:\u0022https://player.invalid/1\u0022}]') }"></div>"#
                    .into(),
            ),
            _ => Err(ExtError::Http("missing fixture".into())),
        }
    }

    async fn fetch_page(&self, url: &str) -> ExtResult<Page> {
        match url {
            "https://example.invalid/item/" => Ok(Page {
                url: url.into(),
                body: "<div class='downloads'><a href='/server/'>Server 1</a></div>".into(),
                media_type: Some("text/html".into()),
                disposition: None,
                is_media: false,
                is_hls: false,
            }),
            "https://example.invalid/server/" => Ok(Page {
                url: "https://cdn.invalid/video.mp4".into(),
                body: String::new(),
                media_type: Some("video/mp4".into()),
                disposition: None,
                is_media: true,
                is_hls: false,
            }),
            "https://example.invalid/?q=hello+world" => Ok(Page {
                url: url.into(),
                body: self.fetch(url).await?,
                media_type: Some("text/html".into()),
                disposition: None,
                is_media: false,
                is_hls: false,
            }),
            _ => Err(ExtError::Http("missing page".into())),
        }
    }
}

fn steps(value: Value) -> Result<Vec<RecipeStep>, serde_json::Error> {
    serde_json::from_value(value)
}

#[tokio::test]
async fn generic_transforms_and_embedded_json() -> Result<(), Box<dyn std::error::Error>> {
    let steps = steps(json!([
        {"op":"set", "value":"  Hello   WORLD ", "output":"raw"},
        {"op":"normalize", "input":"raw", "output":"normalized"},
        {"op":"capture", "input":"normalized", "pattern":"^([a-z])", "output":"first"},
        {"op":"take", "input":"first", "output":"letter"},
        {"op":"encode", "input":"normalized", "output":"encoded"},
        {"op":"format", "template":"https://example.invalid/?q={encoded}", "output":"search_url"},
        {"op":"set", "value":"https://example.invalid/a/b/", "output":"base"},
        {"op":"join_url", "base":"base", "input":"search_url", "output":"absolute"},
        {"op":"fetch", "input":"search_url", "format":"html", "output":"page"},
        {"op":"capture", "input":"page", "pattern":"(?s)JSON\\.parse\\('(.*?)'\\)", "output":"raw_json"},
        {"op":"decode_escapes", "input":"raw_json", "output":"json_text"},
        {"op":"parse_json", "input":"json_text", "output":"parsed"},
        {"op":"json_path", "input":"parsed", "path":"$.*.t", "output":"urls"},
        {"op":"slice", "input":"urls", "start":0, "end":1, "output":"one"},
        {"op":"take", "input":"one", "output":"url"},
        {"op":"set", "value":[
            {"quality":"4k","seeds":"1,405"},
            {"quality":"1080","seeds":"5"}
        ], "output":"rows"},
        {"op":"lookup", "input":"rows", "field":"quality", "map":{"4k":"2160p"}, "output":"mapped"},
        {"op":"parse_number", "input":"mapped", "field":"seeds", "strip":",", "output":"numeric"},
        {"op":"sort", "input":"numeric", "key":"seeds", "descending":true, "output":"sorted"},
        {"op":"take", "input":"sorted", "output":"best"},
        {"op":"map", "input":"sorted", "fields":{"label":"{quality}:{seeds}", "url":"{url}"}, "output":"records"}
    ]))?;
    let output = execute(&steps, BTreeMap::new(), &Fixture).await?;
    let values = run_values(&steps).await?;
    assert_eq!(values["letter"], json!("h"));
    assert_eq!(values["encoded"], json!("hello+world"));
    assert_eq!(values["url"], json!("https://player.invalid/1"));
    assert_eq!(values["mapped"][0]["quality"], json!("2160p"));
    assert_eq!(values["sorted"][0]["seeds"], json!(1405));
    let _ = output;
    Ok(())
}

async fn run_values(
    steps: &[RecipeStep],
) -> Result<BTreeMap<String, Value>, Box<dyn std::error::Error>> {
    // Use a tiny wrapper: expose values by appending emit steps is not possible,
    // so capture them through a final choice continuation payload.
    let mut all = steps.to_vec();
    all.push(serde_json::from_value(
        json!({"op":"choices", "input":"sorted", "label":"quality"}),
    )?);
    let output = execute(&all, BTreeMap::new(), &Fixture).await?;
    let Some(FlowOutcome::Choice { continuation, .. }) = output.flow else {
        return Err("missing choice".into());
    };
    let values: BTreeMap<String, Value> = serde_json::from_value(continuation["values"].clone())?;
    Ok(values)
}

#[tokio::test]
async fn resolve_chain_follows_to_media() -> Result<(), Box<dyn std::error::Error>> {
    let resolve = steps(json!([
        {"op":"resolve_chain",
         "url":"url", "title":"title", "referer":"url",
         "downloads":".downloads a[href]", "entries":"", "generic_links":"",
         "junk":"junk",
         "output":"media"},
        {"op":"emit_media", "input":"media", "kind":"media"}
    ]))?;
    let values = BTreeMap::from([
        ("url".into(), json!("https://example.invalid/item/")),
        ("title".into(), json!("Example")),
        ("junk".into(), json!(["Share"])),
    ]);
    let output = execute(&resolve, values, &Fixture).await?;
    let Some(FlowOutcome::Ready { request }) = output.flow else {
        return Err("missing media".into());
    };
    assert_eq!(request.url, "https://cdn.invalid/video.mp4");
    assert_eq!(
        request.referer.as_deref(),
        Some("https://example.invalid/item/")
    );
    Ok(())
}

#[tokio::test]
async fn conditional_steps_regex_and_fail() -> Result<(), Box<dyn std::error::Error>> {
    let steps = steps(json!([
        {"op":"normalize", "input":"query", "output":"needle"},
        {"op":"validate", "input":"needle", "rule":"non_empty", "message":"Enter a title."},
        {"op":"if",
         "condition":{"type":"truthy", "input":"year"},
         "then_steps":[
             {"op":"validate", "input":"year", "rule":"release_year", "message":"Use a release year."}
         ],
         "else_steps":[
             {"op":"validate", "input":"needle", "rule":"ascii_first_letter", "message":"Add a year."}
         ]},
        {"op":"if",
         "condition":{"type":"regex", "input":"needle", "pattern":"\\b2020\\s*$"},
         "then_steps":[{"op":"set", "value":true, "output":"has_year"}],
         "else_steps":[{"op":"set", "value":false, "output":"has_year"}]}
    ]))?;
    let values = BTreeMap::from([
        ("query".into(), json!("  Example 2020 ")),
        ("year".into(), json!(2020)),
    ]);
    let output = execute(&steps, values.clone(), &Fixture).await?;
    assert!(output.flow.is_none());
    let mut bad = values;
    bad.insert("year".into(), Value::Null);
    bad.insert("query".into(), json!("1917"));
    assert!(execute(&steps, bad, &Fixture).await.is_err());
    Ok(())
}

#[test]
fn extended_manifest_validates() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: RecipeManifest = serde_json::from_str(
        r#"{
      "schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
      "id":"fixture","name":"Fixture","version":"1.0.0","description":"Fixture",
      "permissions":{"hosts":["example.invalid"]},
      "search":[{"op":"lookup","input":"x","map":{"a":"b"},"output":"y"}],
      "resolve":[{"op":"resolve_chain","url":"u","title":"t","downloads":"a",
        "entries":"","generic_links":"","output":"m"}]
    }"#,
    )?;
    let version = Version::parse("0.1.0")?;
    openstream_core::recipe::validate_compatibility(&manifest, &version)?;
    openstream_core::recipe::validate_manifest(&manifest)?;
    Ok(())
}

#[tokio::test]
async fn nested_settings_paths_and_dynamic_templates() -> Result<(), Box<dyn std::error::Error>> {
    let steps = steps(json!([
        {"op":"get", "input":"domains", "path":"site", "output":"site"},
        {"op":"get", "input":"endpoints", "path":"by_year", "output":"by_year"},
        {"op":"set", "value":2023, "output":"year"},
        {"op":"render", "input":"by_year", "output":"path"},
        {"op":"format", "template":"{site}{path}", "output":"url"},
        {"op":"set", "value":["/a", "/other/"], "output":"raw_links"},
        {"op":"set", "value":"https://example.invalid/base/", "output":"base"},
        {"op":"join_url", "base":"base", "input":"raw_links", "output":"links"},
        {"op":"filter", "input":"links", "predicate":"path_equals", "value":"/a", "output":"matched"}
    ]))?;
    let values = BTreeMap::from([
        ("domains".into(), json!({"site":"https://example.invalid"})),
        ("endpoints".into(), json!({"by_year":"/year/{year}/"})),
    ]);
    let mut all = steps.clone();
    all.push(serde_json::from_value(
        json!({"op":"choices","input":"matched","label":"value"}),
    )?);
    let output = execute(&all, values, &Fixture).await?;
    let Some(FlowOutcome::Choice { continuation, .. }) = output.flow else {
        return Err("missing choice".into());
    };
    let result: BTreeMap<String, Value> = serde_json::from_value(continuation["values"].clone())?;
    assert_eq!(result["url"], json!("https://example.invalid/year/2023/"));
    assert_eq!(result["matched"], json!(["https://example.invalid/a"]));
    Ok(())
}

#[tokio::test]
async fn templated_regex_filter_renders_at_runtime() -> Result<(), Box<dyn std::error::Error>> {
    let steps = steps(json!([
        {"op": "set", "value": [
            {"title": "Avatar (2009)"},
            {"title": "Avatar (2022)"},
            {"title": "Avatar (20090)"}
        ], "output": "rows"},
        {"op": "filter", "input": "rows", "field": "title", "predicate": "regex",
         "value": "(?:^|[^0-9]){year}(?:[^0-9]|$)", "output": "matched"},
        {"op": "choices", "input": "matched", "label": "title"}
    ]))?;
    let values = BTreeMap::from([("year".into(), json!(2009))]);
    let output = execute(&steps, values, &Fixture).await?;
    let Some(FlowOutcome::Choice { prompt, .. }) = output.flow else {
        return Err("missing choice".into());
    };
    assert_eq!(prompt.options.len(), 1);
    assert_eq!(prompt.options[0].label, "Avatar (2009)");
    Ok(())
}

#[test]
fn dynamic_regex_invalid_template_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: RecipeManifest = serde_json::from_str(
        r#"{
      "schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
      "id":"fixture","name":"Fixture","version":"1.0.0","description":"Fixture",
      "permissions":{"hosts":["example.invalid"]},
      "search":[{"op":"filter","input":"rows","field":"title","predicate":"regex",
        "value":"(?:^|[^0-9]){bad-name!}(?:[^0-9]|$)","output":"matched"}]
    }"#,
    )?;
    assert!(openstream_core::recipe::validate_manifest(&manifest).is_err());
    Ok(())
}

#[test]
fn object_setting_is_validated() -> Result<(), Box<dyn std::error::Error>> {
    let manifest: RecipeManifest = serde_json::from_str(
        r#"{
      "schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
      "id":"fixture","name":"Fixture","version":"1.0.0","description":"Fixture",
      "permissions":{"hosts":["example.invalid"]},
      "settings":{"endpoints":{"type":"object","default":{"by_year":"/year/{year}/"}}}
    }"#,
    )?;
    openstream_core::recipe::validate_manifest(&manifest)?;
    let nested: RecipeManifest = serde_json::from_str(
        r#"{
      "schemaVersion":1,"apiVersion":"^1.0","minAppVersion":"0.1.0",
      "id":"fixture","name":"Fixture","version":"1.0.0","description":"Fixture",
      "permissions":{"hosts":["example.invalid"]},
      "settings":{"endpoints":{"type":"object","default":{"a":{"b":{"c":{"d":{"e":{"f":1}}}}}}}}
    }"#,
    )?;
    assert!(openstream_core::recipe::validate_manifest(&nested).is_err());
    Ok(())
}
