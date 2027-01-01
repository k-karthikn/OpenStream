use openstream_core::matching;
use serde_json::Value;

#[test]
fn recorded_python_cases_match() -> Result<(), Box<dyn std::error::Error>> {
    for line in include_str!("fixtures/matching-cases.jsonl").lines() {
        let case: Value = serde_json::from_str(line)?;
        let args = case["args"].as_array().ok_or("missing args")?;
        let first = args
            .first()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let mode = case["kwargs"]["mode"]
            .as_str()
            .unwrap_or("smart")
            .to_owned();
        let expected = &case["ok"];
        match case["fn"].as_str().ok_or("missing function")? {
            "normalize_text" => assert_eq!(matching::normalize_text(first)?, *expected),
            "compact_text" => assert_eq!(matching::compact_text(first)?, *expected),
            "matches" => {
                let query = args.get(1).and_then(Value::as_str).map(str::to_owned);
                assert_eq!(
                    matching::matches(first, query, mode)?,
                    expected.as_bool().ok_or("invalid bool")?
                );
            }
            "match_score" => {
                let query = args
                    .get(1)
                    .and_then(Value::as_str)
                    .ok_or("invalid query")?
                    .to_owned();
                let actual = matching::match_score(first, query, mode)?;
                if expected.is_null() {
                    assert!(actual.is_none(), "{line}");
                } else {
                    let actual = actual.ok_or("missing score")?;
                    let tuple = &expected["$tuple"];
                    assert_eq!(actual["$tuple"][0], tuple[0], "{line}");
                    let score = tuple[1]
                        .as_f64()
                        .or_else(|| tuple[1]["$float"].as_str()?.parse().ok())
                        .ok_or("invalid score")?;
                    let actual = actual["$tuple"][1].as_f64().ok_or("invalid result")?;
                    assert!((actual - score).abs() < 1e-12, "{line}");
                }
            }
            _ => return Err("unknown function".into()),
        }
    }
    Ok(())
}
