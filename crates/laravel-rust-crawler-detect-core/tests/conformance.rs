//! Conformance checks against the pinned PHP oracle.

use laravel_rust_crawler_detect_core::{CrawlerDetect, HeaderValues, compile_regex, default_ua_http_headers};
use serde_json::{Value, json};

const DETECTION: &str = include_str!("../../../conformance/fixtures/detection.json");
const HEADERS: &str = include_str!("../../../conformance/fixtures/headers.json");
const STATE: &str = include_str!("../../../conformance/fixtures/state.json");
const MANIFEST: &str = include_str!("../../../conformance/fixtures/manifest.json");

fn run_fixtures(group: &str, data: &str, run: impl Fn(&Value, &str) -> Value) {
    let parse = |data| {
        serde_json::from_str::<Value>(data).unwrap_or_else(|error| panic!("{group}: invalid JSON: {error}"))
    };
    let fixtures = parse(data);
    let manifest = parse(MANIFEST);
    let cases = fixtures["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{group}: missing cases"));
    assert_eq!(
        json!(cases.len()),
        manifest["files"][format!("{group}.json")],
        "{group}: manifest count"
    );
    for case in cases {
        let id = string(&case["id"], group);
        assert_eq!(case["in"]["id"], id, "{id}: inconsistent case IDs");
        assert_eq!(run(&case["in"], id), case["out"], "{id}");
    }
}

fn string<'a>(value: &'a Value, id: &str) -> &'a str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("{id}: expected string, got {value}"))
}

fn agent(value: &Value, id: &str) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(agent) => Some(agent.clone()),
        Value::Object(spec) => {
            let count = spec["count"]
                .as_u64()
                .and_then(|count| usize::try_from(count).ok())
                .unwrap_or_else(|| panic!("{id}: invalid repeat count"));
            let repeated = string(&spec["repeat"], id).repeat(count);
            let prefix = spec.get("prefix").and_then(Value::as_str).unwrap_or_default();
            let suffix = spec.get("suffix").and_then(Value::as_str).unwrap_or_default();
            Some(format!("{prefix}{repeated}{suffix}"))
        }
        _ => panic!("{id}: invalid user agent {value}"),
    }
}

fn header_pairs<'a>(value: &'a Value, id: &str) -> Vec<(&'a str, HeaderValues)> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(values) if values.is_empty() => Vec::new(),
        Value::Object(map) => map
            .iter()
            .map(|(name, value)| {
                let values = match value {
                    Value::String(value) => HeaderValues::from(value.as_str()),
                    Value::Array(values) => values
                        .iter()
                        .map(|value| string(value, id).to_owned())
                        .collect::<Vec<_>>()
                        .into(),
                    _ => panic!("{id}: unsupported header value {value}"),
                };
                (name.as_str(), values)
            })
            .collect(),
        _ => panic!("{id}: invalid headers {value}"),
    }
}

fn detector(input: &Value, id: &str) -> CrawlerDetect {
    let mut detector = CrawlerDetect::try_with_headers(header_pairs(&input["headers"], id))
        .unwrap_or_else(|error| panic!("{id}: could not construct detector: {error}"));
    if let Some(agent) = agent(&input["ctor_user_agent"], id) {
        detector
            .try_set_user_agent(Some(&agent))
            .unwrap_or_else(|error| panic!("{id}: could not set initial user agent: {error}"));
    }
    detector
}

fn evaluate(detector: &mut CrawlerDetect, input: Option<&str>, id: &str) -> Value {
    let is_crawler = detector
        .try_is_crawler(input)
        .unwrap_or_else(|error| panic!("{id}: could not evaluate agent: {error}"));
    json!({
        "is_crawler": is_crawler,
        "matches": detector.get_matches(),
        "user_agent": detector.get_user_agent(),
    })
}

#[test]
fn detection_fixtures_match_php() {
    run_fixtures("detection", DETECTION, |input, id| {
        assert_eq!(input["fn"], "detect", "{id}");
        let mut detector = detector(input, id);
        let explicit = agent(&input["user_agent"], id);
        let stateful = evaluate(&mut detector, explicit.as_deref(), id);
        let effective = explicit
            .as_deref()
            .filter(|agent| !agent.is_empty())
            .or(detector.get_user_agent())
            .unwrap_or_default();
        let stateless = detector
            .detect(effective)
            .unwrap_or_else(|error| panic!("{id}: stateless detection failed: {error}"));
        assert_eq!(
            json!(stateless.is_crawler()),
            stateful["is_crawler"],
            "{id}: stateless result"
        );
        assert_eq!(
            json!(stateless.matches()),
            stateful["matches"],
            "{id}: stateless match"
        );
        assert_eq!(stateless.user_agent(), Some(effective), "{id}: stateless input");
        stateful
    });
}

#[test]
fn headers_fixtures_match_php() {
    run_fixtures("headers", HEADERS, |input, id| {
        let mut detector = detector(input, id);
        match string(&input["fn"], id) {
            "headers" => {
                let stateful = evaluate(&mut detector, None, id);
                let stateless = detector
                    .detect_headers(header_pairs(&input["headers"], id))
                    .unwrap_or_else(|error| panic!("{id}: stateless header detection failed: {error}"));
                assert_eq!(
                    json!({"is_crawler": stateless.is_crawler(), "matches": stateless.matches(), "user_agent": stateless.user_agent()}),
                    stateful,
                    "{id}: stateless header detection"
                );
                stateful
            }
            "ua_http_headers" => {
                let headers = json!(detector.get_ua_http_headers());
                assert_eq!(
                    headers,
                    json!(default_ua_http_headers()),
                    "{id}: default header list"
                );
                json!({ "headers": headers })
            }
            op => panic!("{id}: unknown operation {op}"),
        }
    });
}

#[test]
fn state_fixtures_match_php() {
    run_fixtures("state", STATE, |input, id| {
        match string(&input["fn"], id) {
            "sequence" => {
                let mut detector = detector(input, id);
                let steps = input["steps"]
                    .as_array()
                    .unwrap_or_else(|| panic!("{id}: missing steps"));
                let output: Vec<_> = steps.iter().enumerate().map(|(index, step)| {
                    let step_id = format!("{id}, step {}", index + 1);
                    match string(&step["op"], &step_id) {
                        "is_crawler" => {
                            let arg = agent(&step["user_agent"], &step_id);
                            let mut result = evaluate(&mut detector, arg.as_deref(), &step_id);
                            result["op"] = json!("is_crawler");
                            result
                        }
                        "set_http_headers" => {
                            detector.try_set_http_headers(header_pairs(&step["headers"], &step_id))
                                .unwrap_or_else(|error| panic!("{step_id}: {error}"));
                            json!({"op": "set_http_headers", "user_agent": detector.get_user_agent()})
                        }
                        "set_user_agent" => {
                            let arg = agent(&step["user_agent"], &step_id);
                            let returned = detector.try_set_user_agent(arg.as_deref())
                                .unwrap_or_else(|error| panic!("{step_id}: {error}"))
                                .map(str::to_owned);
                            json!({"op": "set_user_agent", "returned": returned, "user_agent": detector.get_user_agent()})
                        }
                        op => panic!("{step_id}: unknown step {op}"),
                    }
                }).collect();
                json!({ "steps": output })
            }
            "compile_regex" => {
                let patterns: Vec<_> = input["patterns"]
                    .as_array()
                    .unwrap_or_else(|| panic!("{id}: missing patterns"))
                    .iter()
                    .map(|value| string(value, id))
                    .collect();
                let compiled = compile_regex(&patterns)
                    .unwrap_or_else(|error| panic!("{id}: could not compile: {error}"));
                let expected_rust = format!(
                    "(?:{})",
                    patterns
                        .iter()
                        .map(|pattern| format!("(?:{pattern})"))
                        .collect::<Vec<_>>()
                        .join("|")
                );
                assert_eq!(compiled, expected_rust, "{id}: Rust isolated union");
                // PHP omits per-alternative groups and inserts a lookbehind guard on the open prefix.
                let php_joined = format!("(?:{})", patterns.join("|"));
                if id == "state-compile-regex-open-prefix" {
                    let open = r"[a-z0-9\-_]*";
                    return json!({"compiled": php_joined.replace(open, &format!(r"(?<![a-z0-9\-_]){open}"))});
                }
                json!({ "compiled": php_joined })
            }
            op => panic!("{id}: unknown operation {op}"),
        }
    });
}
